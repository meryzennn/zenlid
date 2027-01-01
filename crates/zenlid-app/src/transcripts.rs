//! Read-only Claude transcript watcher. Paths come from the profile, never from hook payloads.

use std::cell::UnsafeCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::hash::{DefaultHasher, Hasher};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{FILETIME, HANDLE, SYSTEMTIME, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_ACTION_MODIFIED, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_OVERLAPPED,
    FILE_NAME_NORMALIZED, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle,
    GetFinalPathNameByHandleW, ReadDirectoryChangesW,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTimeEx};
pub use zenlid_core::tokens::UsageSnapshot;
use zenlid_core::tokens::{self, Transcript};

const HISTORY: Duration = Duration::from_secs(7 * 24 * 3600);
// Bound transient JSON, file cursors and retained contributions separately. Never publish
// a partial sum if a profile exceeds the index budget.
const MAX_LINE: u64 = 1024 * 1024;
const MAX_FILES: usize = 4096;
const MAX_MESSAGES: usize = 65_536;

#[derive(Default)]
struct Selection {
    session: Option<String>,
    resets_at: Option<i64>,
}

#[derive(Default)]
struct Request {
    selection: Option<Selection>,
    refresh: bool,
}

struct Control {
    event: OwnedHandle,
    stop: AtomicBool,
    request: Mutex<Request>,
}

impl Control {
    fn wake(&self) {
        // SAFETY: The shared controller owns this event throughout the call.
        unsafe {
            let _ = SetEvent(handle(&self.event));
        }
    }
}

pub struct Transcripts {
    control: Arc<Control>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Transcripts {
    pub fn start(
        profile: PathBuf,
        publish: impl Fn(UsageSnapshot) + Send + 'static,
    ) -> io::Result<Self> {
        let control = Arc::new(Control {
            event: event(false)?,
            stop: AtomicBool::new(false),
            request: Mutex::default(),
        });
        let shared = Arc::clone(&control);
        let worker = thread::Builder::new()
            .name("transcripts".into())
            .spawn(move || {
                run(&profile, &shared, publish);
            })?;
        Ok(Self {
            control,
            worker: Some(worker),
        })
    }

    pub fn select(&self, session: Option<&str>, resets_at: Option<i64>) {
        self.control
            .request
            .lock()
            .expect("request lock poisoned")
            .selection = Some(Selection {
            session: session.map(str::to_owned),
            resets_at,
        });
        self.control.wake();
    }

    pub fn refresh(&self) {
        self.control
            .request
            .lock()
            .expect("request lock poisoned")
            .refresh = true;
        self.control.wake();
    }
}

impl Drop for Transcripts {
    fn drop(&mut self) {
        self.control.stop.store(true, Ordering::Relaxed);
        self.control.wake();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run(profile: &Path, control: &Control, publish: impl Fn(UsageSnapshot)) {
    let Ok(profile) = profile_root(profile) else {
        return;
    };
    let projects = profile.join("projects");
    let mut scanner = Scanner::default();
    let mut watcher = None;
    let mut selection = Selection::default();
    let mut previous = None;
    let mut reconcile = true;
    let mut day = None;
    let mut changed = BTreeSet::<PathBuf>::new();
    while !control.stop.load(Ordering::Relaxed) {
        let request = std::mem::take(&mut *control.request.lock().expect("request lock poisoned"));
        if let Some(next) = request.selection {
            selection = next;
        }
        if request.refresh {
            day = None;
            // A handle surviving sleep may still refer to a replaced projects tree.
            watcher = None;
        }
        let time = SystemTime::now();
        if watcher.is_none() {
            // Arm before discovery so writes during the scan cannot fall in a gap.
            watcher = Watcher::start(&projects, true)
                .or_else(|_| Watcher::start(&profile, false))
                .ok();
            reconcile = true;
        }
        let result = if reconcile {
            scanner.discover(&projects, time, &control.stop)
        } else {
            changed
                .iter()
                .try_for_each(|path| scanner.update(path, time, &control.stop))
        };
        changed.clear();
        reconcile = result.is_err();
        if control.stop.load(Ordering::Relaxed) {
            return;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        if day.is_none_or(|(start, end)| now < start || now >= end) {
            day = local_day(now, local_date);
        }
        let snapshot = if reconcile {
            UsageSnapshot {
                session_id: selection.session.clone(),
                ..UsageSnapshot::default()
            }
        } else {
            scanner.snapshot(&selection, now, day.map(|(start, _)| start))
        };
        if previous.as_ref() != Some(&snapshot) {
            previous = Some(snapshot.clone());
            publish(snapshot);
        }
        let mut wake = day.map_or(now + 60, |(_, end)| end);
        if let Some(reset) = selection.resets_at.filter(|&reset| reset > now) {
            wake = wake.min(reset);
        }
        if watcher.is_none() || reconcile {
            wake = wake.min(now + 30);
        }
        let mut events = [handle(&control.event), HANDLE::default()];
        let count = if let Some(watch) = &watcher {
            events[1] = handle(&watch.event);
            2
        } else {
            1
        };
        // SAFETY: Both owners outlive this wait. No event is shared with other waiters.
        let event = unsafe {
            WaitForMultipleObjects(&events[..count], false, ((wake - now) * 1000) as u32)
        };
        if event == WAIT_TIMEOUT {
            reconcile = true;
        } else if event.0 == WAIT_OBJECT_0.0 + 1 {
            let watch = watcher.as_mut().expect("second event requires watcher");
            match watch.changes(&projects, &mut changed) {
                Ok(full) => reconcile |= full,
                Err(_) => watcher = None,
            }
        } else if event != WAIT_OBJECT_0 {
            return;
        }
    }
}

pub fn local_date(seconds: i64) -> Option<(u16, u16, u16)> {
    let ticks = ((seconds + 11_644_473_600) as u64) * 10_000_000;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    // SAFETY: All inputs and outputs are distinct initialized structures. None uses the system zone.
    unsafe {
        FileTimeToSystemTime(&file, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut local).ok()?;
    }
    Some((local.wYear, local.wMonth, local.wDay))
}

/// The first second of the local day of `now`, and that of the next day.
pub fn local_day(now: i64, date_at: impl Fn(i64) -> Option<(u16, u16, u16)>) -> Option<(i64, i64)> {
    // Search UTC for date boundaries rather than assuming a 24-hour day or converting an
    // ambiguous/nonexistent local midnight back to UTC.
    let today = date_at(now)?;
    let boundary = |mut low, mut high, inclusive| {
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            let date = date_at(middle)?;
            if date < today || (inclusive && date == today) {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(high)
    };
    let span = 48 * 3600;
    Some((
        boundary(now - span, now, false)?,
        boundary(now, now + span, true)?,
    ))
}

pub fn handle(file: &impl AsRawHandle) -> HANDLE {
    HANDLE(file.as_raw_handle())
}

pub fn event(manual: bool) -> io::Result<OwnedHandle> {
    // SAFETY: An unnamed event with default security, returned to a single owner.
    let event = unsafe { CreateEventW(None, manual, false, None)? };
    // SAFETY: CreateEventW succeeded; OwnedHandle closes the handle exactly once.
    Ok(unsafe { OwnedHandle::from_raw_handle(event.0) })
}

fn final_path(file: &File) -> io::Result<PathBuf> {
    let mut name = vec![0u16; 512];
    loop {
        // SAFETY: The handle is live and the API receives the exact writable buffer length.
        let size =
            unsafe { GetFinalPathNameByHandleW(handle(file), &mut name, FILE_NAME_NORMALIZED) }
                as usize;
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        if size < name.len() {
            return Ok(OsString::from_wide(&name[..size]).into());
        }
        name.resize(size + 1, 0);
    }
}

/// The real path of a folder that no reparse point leads to.
pub fn profile_root(profile: &Path) -> io::Result<PathBuf> {
    if !profile.is_absolute()
        || profile
            .components()
            .any(|part| part == Component::ParentDir)
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut prefix = PathBuf::new();
    for part in profile.components() {
        prefix.push(part);
        if matches!(part, Component::Normal(_)) && !plain(&fs::symlink_metadata(&prefix)?) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(profile)?;
    let metadata = file.metadata()?;
    if !metadata.is_dir() || !plain(&metadata) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    final_path(&file)
}

pub fn plain(metadata: &fs::Metadata) -> bool {
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
}

fn directory(path: &Path, watch: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    let mut flags = FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0;
    if watch {
        flags |= FILE_FLAG_OVERLAPPED.0;
    } else {
        // Pin the directory against renames while enumerating its immediate children.
        options.share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0);
    }
    let file = options.read(true).custom_flags(flags).open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_dir() || !plain(&metadata) || final_path(&file)? != path {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}

#[derive(Default)]
struct Scanner {
    files: BTreeMap<PathBuf, Log>,
    count: usize,
}

impl Scanner {
    fn snapshot(&self, selection: &Selection, now: i64, midnight: Option<i64>) -> UsageSnapshot {
        let session = selection.session.as_deref();
        let mut snapshot = tokens::aggregate(
            self.files
                .values()
                .map(|log| (log.session.as_ref(), &log.transcript)),
            session,
            now,
            midnight,
            selection.resets_at,
        );
        if let Some(session) = session {
            snapshot.model = self
                .files
                .iter()
                .filter(|(path, log)| log.session.as_ref() == session && !is_subagent_log(path))
                .filter_map(|(_, log)| log.transcript.model(now))
                .max_by_key(|(time, _)| *time)
                .map(|(_, model)| model.into());
        }
        snapshot
    }

    fn discover(&mut self, root: &Path, now: SystemTime, stop: &AtomicBool) -> io::Result<()> {
        let mut paths = BTreeSet::new();
        collect(root, 0, now, stop, &mut paths)?;
        self.files.retain(|path, _| paths.contains(path));
        self.count = self
            .files
            .values()
            .map(|log| log.transcript.message_count())
            .sum();
        for path in paths {
            self.update(&path, now, stop)?;
        }
        Ok(())
    }

    fn update(&mut self, path: &Path, now: SystemTime, stop: &AtomicBool) -> io::Result<()> {
        if stop.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let Some(session) = owner(path) else {
            return Ok(());
        };
        let source = Source::open(path, now);
        // A temporary sharing violation should not erase the last complete observation.
        if source
            .as_ref()
            .is_err_and(|e| matches!(e.raw_os_error(), Some(32 | 33)))
        {
            return Ok(());
        }
        let previous = self.files.remove(path);
        if let Some(log) = &previous {
            self.count -= log.transcript.message_count();
        }
        let Ok(mut source) = source else {
            return Ok(());
        };
        if self.files.len() >= MAX_FILES {
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        let mut log = match previous {
            Some(log) if source.continues(&log)? => log,
            _ => Log::new(session, source.id),
        };
        if log.stamp != Some(source.stamp) {
            log.read(&mut source, MAX_MESSAGES - self.count, stop)?;
        }
        self.count += log.transcript.message_count();
        self.files.insert(path.to_owned(), log);
        Ok(())
    }
}

fn owner(path: &Path) -> Option<&str> {
    if path.extension()? != "jsonl" {
        return None;
    }
    let parent = path.parent()?;
    let session = if is_subagent_log(path) {
        parent.parent()?.file_name()?
    } else {
        path.file_stem()?
    };
    session
        .to_str()
        .filter(|id| !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control))
}

fn is_subagent_log(path: &Path) -> bool {
    let mut dirs = path.ancestors().skip(1);
    dirs.next()
        .and_then(Path::file_name)
        .is_some_and(|name| name == "subagents")
        && dirs
            .nth(2)
            .and_then(Path::file_name)
            .is_some_and(|name| name == "projects")
}

fn recent(metadata: &fs::Metadata, now: SystemTime) -> bool {
    metadata
        .modified()
        .is_ok_and(|at| now.duration_since(at).unwrap_or_default() <= HISTORY)
}

fn collect(
    dir: &Path,
    depth: usize,
    now: SystemTime,
    stop: &AtomicBool,
    paths: &mut BTreeSet<PathBuf>,
) -> io::Result<()> {
    let Ok(_guard) = directory(dir, false) else {
        return Ok(());
    };
    for item in fs::read_dir(dir)? {
        if stop.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let item = item?;
        let metadata = item.metadata()?;
        if !plain(&metadata) {
            continue;
        }
        if metadata.is_dir() && (depth < 2 || depth == 2 && item.file_name() == "subagents") {
            collect(&item.path(), depth + 1, now, stop, paths)?;
        } else if metadata.is_file() && matches!(depth, 1 | 3) && recent(&metadata, now) {
            let path = item.path();
            if owner(&path).is_some() {
                if paths.len() >= MAX_FILES {
                    return Err(io::ErrorKind::OutOfMemory.into());
                }
                paths.insert(path);
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    length: u64,
    modified: SystemTime,
}

struct Source {
    file: File,
    id: (u32, u32, u32),
    stamp: Stamp,
}

impl Source {
    fn open(path: &Path, now: SystemTime) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)?;
        let metadata = file.metadata()?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: The output is initialized and the same handle is used for validation and reads.
        unsafe {
            GetFileInformationByHandle(handle(&file), &mut info)?;
        }
        if !metadata.is_file()
            || !plain(&metadata)
            || info.nNumberOfLinks != 1
            || !recent(&metadata, now)
            || final_path(&file)? != path
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(Self {
            file,
            id: (
                info.dwVolumeSerialNumber,
                info.nFileIndexHigh,
                info.nFileIndexLow,
            ),
            stamp: Stamp {
                length: metadata.len(),
                modified: metadata.modified()?,
            },
        })
    }

    fn continues(&mut self, log: &Log) -> io::Result<bool> {
        let Some(old) = log.stamp else {
            return Ok(false);
        };
        if self.id != log.id || self.stamp.length < old.length {
            return Ok(false);
        }
        if self.stamp.length == old.length && self.stamp != old {
            return Ok(false);
        }
        // A truncate followed by immediate regrowth can appear as a single size notification.
        Ok(checkpoint(&mut self.file, log.offset)? == log.checkpoint)
    }
}

fn checkpoint(file: &mut File, offset: u64) -> io::Result<u64> {
    let mut bytes = [0; 128];
    let mut hash = DefaultHasher::new();
    // Check both ends of the consumed prefix; rotated rows often share a usage suffix.
    let head = offset.min(bytes.len() as u64);
    let tail = (offset - head).min(bytes.len() as u64);
    for (start, size) in [(0, head), (offset - tail, tail)] {
        if size == 0 {
            break;
        }
        file.seek(SeekFrom::Start(start))?;
        file.read_exact(&mut bytes[..size as usize])?;
        hash.write(&bytes[..size as usize]);
    }
    Ok(hash.finish())
}

struct Log {
    session: Box<str>,
    id: (u32, u32, u32),
    stamp: Option<Stamp>,
    offset: u64,
    checkpoint: u64,
    skipping: bool,
    transcript: Transcript,
}

impl Log {
    fn new(session: &str, id: (u32, u32, u32)) -> Self {
        Self {
            session: session.into(),
            id,
            stamp: None,
            offset: 0,
            checkpoint: 0,
            skipping: false,
            transcript: Transcript::default(),
        }
    }

    fn read(&mut self, source: &mut Source, capacity: usize, stop: &AtomicBool) -> io::Result<()> {
        source.file.seek(SeekFrom::Start(self.offset))?;
        let mut reader = BufReader::new((&mut source.file).take(source.stamp.length - self.offset));
        let mut line = Vec::new();
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            line.clear();
            let bytes = reader
                .by_ref()
                .take(MAX_LINE + 1)
                .read_until(b'\n', &mut line)? as u64;
            if bytes == 0 {
                break;
            }
            let complete = line.last() == Some(&b'\n');
            self.skipping |= bytes > MAX_LINE;
            // Leave an unfinished row on disk; never retain a fragment containing user text.
            if !complete && !self.skipping {
                break;
            }
            if !self.skipping && !self.transcript.record(&line, capacity) {
                return Err(io::ErrorKind::OutOfMemory.into());
            }
            self.offset += bytes;
            self.skipping = !complete;
        }
        self.checkpoint = checkpoint(&mut source.file, self.offset)?;
        self.stamp = Some(source.stamp);
        Ok(())
    }
}

// ReadDirectoryChangesW writes into these allocations until completion, including during
// cancellation. They never move and are only inspected by the worker after completion.
struct Watcher {
    file: File,
    event: OwnedHandle,
    operation: Box<UnsafeCell<OVERLAPPED>>,
    buffer: Box<UnsafeCell<[u32; 8192]>>,
    recursive: bool,
    pending: bool,
}

impl Watcher {
    fn start(path: &Path, recursive: bool) -> io::Result<Self> {
        let event = event(true)?;
        let mut watch = Self {
            file: directory(path, true)?,
            operation: Box::new(UnsafeCell::new(OVERLAPPED {
                hEvent: handle(&event),
                ..Default::default()
            })),
            event,
            buffer: Box::new(UnsafeCell::new([0; 8192])),
            recursive,
            pending: false,
        };
        watch.arm()?;
        Ok(watch)
    }

    fn arm(&mut self) -> io::Result<()> {
        let mut filter = FILE_NOTIFY_CHANGE_DIR_NAME;
        if self.recursive {
            filter |= FILE_NOTIFY_CHANGE_FILE_NAME
                | FILE_NOTIFY_CHANGE_SIZE
                | FILE_NOTIFY_CHANGE_LAST_WRITE
                | FILE_NOTIFY_CHANGE_ATTRIBUTES;
        }
        // SAFETY: DWORD-aligned storage and OVERLAPPED remain uniquely available to the OS
        // until GetOverlappedResult, including on Drop. Only one request can be pending.
        unsafe {
            ReadDirectoryChangesW(
                handle(&self.file),
                self.buffer.get().cast(),
                size_of_val(&*self.buffer) as u32,
                self.recursive,
                filter,
                None,
                Some(self.operation.get()),
                None,
            )?;
        }
        self.pending = true;
        Ok(())
    }

    fn finish(&mut self) -> io::Result<usize> {
        let mut bytes = 0;
        // SAFETY: This is the matching request and handle. Wait for terminal completion.
        let result = unsafe {
            GetOverlappedResult(handle(&self.file), self.operation.get(), &mut bytes, true)
        };
        self.pending = false;
        result?;
        Ok(bytes as usize)
    }

    fn changes(&mut self, root: &Path, changed: &mut BTreeSet<PathBuf>) -> io::Result<bool> {
        let bytes = self.finish()?;
        if !self.recursive {
            return Err(io::ErrorKind::NotFound.into());
        }
        // SAFETY: The request has completed and the next request has not yet been armed.
        let buffer = unsafe { &*self.buffer.get() };
        let full = decode_changes(&buffer[..bytes.div_ceil(4)], root, changed);
        self.arm()?;
        Ok(full)
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        if self.pending {
            // SAFETY: The file and operation stay alive through the subsequent blocking finish.
            unsafe {
                let _ = CancelIoEx(handle(&self.file), Some(self.operation.get()));
            }
            let _ = self.finish();
        }
    }
}

fn decode_changes(mut data: &[u32], root: &Path, changed: &mut BTreeSet<PathBuf>) -> bool {
    // FILE_NOTIFY_INFORMATION is a DWORD header followed by a non-terminated UTF-16 name.
    // Zero bytes (overflow), an ambiguous name or a directory move requires rediscovery.
    while let [next, action, length, rest @ ..] = data {
        let length = *length as usize;
        if !length.is_multiple_of(2) || length > size_of_val(rest) {
            return true;
        }
        // SAFETY: The aligned name is within the completed notification, with even byte count.
        let name = unsafe { std::slice::from_raw_parts(rest.as_ptr().cast::<u16>(), length / 2) };
        if name.contains(&0) || name.contains(&(b':' as u16)) {
            return true;
        }
        let relative = PathBuf::from(OsString::from_wide(name));
        if !relative
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
        {
            return true;
        }
        let depth = relative.components().count();
        let is_log = relative.extension().is_some_and(|ext| ext == "jsonl")
            && (depth == 2
                || depth == 4
                    && relative
                        .parent()
                        .and_then(Path::file_name)
                        .is_some_and(|dir| dir == "subagents"));
        if is_log {
            changed.insert(root.join(relative));
        } else if *action != FILE_ACTION_MODIFIED.0 && depth <= 3 {
            return true;
        }
        if *next == 0 {
            return false;
        }
        let Some(tail) = data.get(*next as usize / 4..) else {
            return true;
        };
        if *next < 12 {
            return true;
        }
        data = tail;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn local_days_can_shorten_or_lengthen_across_dst() {
        for hours in [23, 25] {
            let end = hours * 3600;
            let date = |t| {
                Some((
                    2026,
                    3,
                    if t < 0 {
                        7
                    } else if t < end {
                        8
                    } else {
                        9
                    },
                ))
            };
            assert_eq!(local_day(12 * 3600, date), Some((0, end)));
        }
    }

    #[test]
    fn partial_rows_truncation_and_rotation_replace_only_the_affected_log() -> io::Result<()> {
        let profile = std::env::temp_dir().join(format!(
            "zenlid-log-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&profile)?;
        let root = profile_root(&profile)?.join("projects");
        let project = root.join("sample");
        let children = project.join("session").join("subagents");
        fs::create_dir_all(&children)?;
        let path = project.join("session.jsonl");
        let first = r#"{"type":"assistant","timestamp":"2020-01-01T00:00:00Z","message":{"id":"one","model":"demo","usage":{"input_tokens":20,"output_tokens":4}}}"#;
        let second = first.replace("one", "two").replace(":4}", ":9}");
        fs::write(&path, format!("{first}\n{}", &second[..40]))?;
        let child = first.replace("demo", "child-model").replace("00Z", "00.9Z");
        fs::write(children.join("worker.jsonl"), format!("{child}\n"))?;
        fs::write(
            project.join("session").join("ignored.jsonl"),
            format!("{second}\n"),
        )?;
        let stop = AtomicBool::new(false);
        let mut scanner = Scanner::default();
        let selection = Selection {
            session: Some("session".into()),
            resets_at: None,
        };
        let count = |scanner: &Scanner| {
            scanner
                .snapshot(&selection, 1_600_000_000, None)
                .session
                .unwrap()
                .tokens()
        };
        scanner.discover(&root, SystemTime::now(), &stop)?;
        assert_eq!(count(&scanner), 24);
        assert_eq!(
            scanner
                .snapshot(&selection, 1_600_000_000, None)
                .model
                .as_deref(),
            Some("demo")
        );
        writeln!(
            OpenOptions::new().append(true).open(&path)?,
            "{}",
            &second[40..]
        )?;
        scanner.update(&path, SystemTime::now(), &stop)?;
        assert_eq!(count(&scanner), 53);
        fs::write(&path, b"bad row\n")?;
        scanner.update(&path, SystemTime::now(), &stop)?;
        assert_eq!(count(&scanner), 24);
        fs::write(&path, format!("{second}\n"))?;
        scanner.update(&path, SystemTime::now(), &stop)?;
        assert_eq!(count(&scanner), 53);
        fs::write(&path, format!("{first}\n{first}\n"))?;
        scanner.update(&path, SystemTime::now(), &stop)?;
        assert_eq!(count(&scanner), 24);
        fs::rename(&path, project.join("archive.bak"))?;
        fs::write(&path, format!("{second}\n"))?;
        scanner.discover(&root, SystemTime::now(), &stop)?;
        assert_eq!(count(&scanner), 53);
        fs::remove_file(&path)?;
        scanner.discover(&root, SystemTime::now(), &stop)?;
        assert_eq!(count(&scanner), 24);
        assert_eq!(
            scanner.snapshot(&selection, 1_600_000_000, None).model,
            None
        );
        fs::remove_dir_all(profile)
    }
}
