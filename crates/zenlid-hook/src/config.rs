//! Per-user settings storage shared by the notch and Settings.

use std::{
    env, fs,
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use windows::{
    Win32::Storage::FileSystem::{FILE_FLAG_DELETE_ON_CLOSE, MoveFileW},
    core::HSTRING,
};
use zenlid_core::config::Config;

const MAX_BYTES: u64 = 2 * 1024 * 1024;

pub fn path() -> io::Result<PathBuf> {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|root| root.join("Zenlid").join("config.json"))
        .ok_or_else(|| io::Error::other("Windows Roaming AppData is unavailable."))
}

pub fn load() -> io::Result<Config> {
    load_at(&path()?)
}

pub fn save(config: &Config) -> io::Result<()> {
    save_at(&path()?, None, config).map(drop)
}

/// Refuse to lose concurrent edits made since the Settings window opened.
pub fn save_if_unchanged(previous: &Config, config: &Config) -> io::Result<()> {
    save_at(&path()?, Some(previous), config).map(drop)
}

pub(crate) fn save_setup<T>(
    previous: &Config,
    config: &Config,
    apply: impl FnOnce() -> T,
) -> io::Result<T> {
    let _lock = save_at(&path()?, Some(previous), config)?;
    Ok(apply())
}

pub(crate) fn with_saved_config(apply: impl FnOnce(&Config)) -> io::Result<()> {
    let path = path()?;
    let _lock = writer(&path)?;
    if let Some(bytes) = read(&path)? {
        apply(&parse(&bytes)?);
    }
    Ok(())
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::other(
            "Settings exceed 2 MB. The file was not changed.",
        ));
    }
    Ok(Some(bytes))
}

fn parse(bytes: &[u8]) -> io::Result<Config> {
    Config::from_json(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
}

fn conflict() -> io::Error {
    io::Error::other("Settings changed elsewhere. Reload before saving.")
}

// The sharing mode serializes writers across processes; Windows removes the lock even after a crash.
fn writer(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(path.with_extension("lock"))
}

fn load_at(path: &Path) -> io::Result<Config> {
    let Some(bytes) = read(path)? else {
        return Ok(Config::default());
    };
    if let Ok(config) = parse(&bytes) {
        return Ok(config);
    }
    let _lock = writer(path)?;
    if read(path)?.as_ref() != Some(&bytes) {
        return Err(conflict());
    }
    let source = HSTRING::from(path);
    for n in 0.. {
        let archive = if n == 0 {
            path.with_extension("broken.json")
        } else {
            path.with_extension(format!("broken.{n}.json"))
        };
        // SAFETY: Both paths are terminated UTF-16 strings. MoveFileW never replaces an existing file.
        match unsafe { MoveFileW(&source, &HSTRING::from(archive.as_path())) } {
            Ok(()) => break,
            Err(error) => {
                let error = io::Error::from_raw_os_error(error.code().0 & 0xffff);
                if error.kind() != io::ErrorKind::AlreadyExists {
                    return Err(error);
                }
            }
        }
    }
    let mut config = Config::default();
    config.recovered = true;
    Ok(config)
}

fn save_at(path: &Path, previous: Option<&Config>, config: &Config) -> io::Result<fs::File> {
    config.validate()?;
    let mut bytes = serde_json::to_vec_pretty(config)?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::other("Settings exceed 2 MB."));
    }
    fs::create_dir_all(
        path.parent()
            .ok_or_else(|| io::Error::other("Missing settings directory."))?,
    )?;
    let lock = writer(path)?;
    let original = read(path)?;
    let mut current = original
        .as_deref()
        .map(parse)
        .transpose()?
        .unwrap_or_default();
    if current.read_only() {
        return Err(io::Error::other(
            "A newer version of Zenlid wrote these settings.",
        ));
    }
    if let Some(previous) = previous {
        current.recovered = previous.recovered;
        if &current != previous {
            return Err(conflict());
        }
    }
    let stage = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&stage)?;
    let result = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        if read(path)? != original {
            return Err(conflict());
        }
        fs::rename(&stage, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(stage);
    }
    result.map(|()| lock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{Arc, Barrier},
        thread,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn failed_saves_preserve_user_settings_and_staging_files() -> io::Result<()> {
        let root = env::temp_dir().join(format!(
            "zenlid config failure {}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock follows the Unix epoch")
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let path = root.join("config.json");
        let broken = b"{broken";
        fs::write(&path, broken)?;

        let mut changed = Config::default();
        changed.display.offset_top = 42;
        assert!(save_at(&path, None, &changed).is_err());
        assert_eq!(fs::read(&path)?, broken);

        let current = Config::default();
        fs::write(&path, serde_json::to_vec(&current)?)?;
        let stage = path.with_extension(format!("{}.tmp", std::process::id()));
        let staged = b"another writer's temporary file";
        fs::write(&stage, staged)?;
        let original = fs::read(&path)?;
        assert!(save_at(&path, None, &changed).is_err());
        assert_eq!(fs::read(&path)?, original);
        assert_eq!(fs::read(&stage)?, staged);

        fs::remove_file(&stage)?;
        let lock = writer(&path)?;
        let original = fs::read(&path)?;
        assert!(save_at(&path, None, &changed).is_err());
        assert_eq!(fs::read(&path)?, original);
        drop(lock);

        let permissions = fs::metadata(&path)?.permissions();
        let mut read_only = permissions.clone();
        read_only.set_readonly(true);
        fs::set_permissions(&path, read_only)?;
        let denied = save_at(&path, None, &changed);
        fs::set_permissions(&path, permissions)?;
        assert!(denied.is_err(), "a read-only config must reject writes");
        assert_eq!(fs::read(&path)?, original);
        fs::remove_dir_all(root)
    }

    #[test]
    fn saved_consent_holds_the_lock_until_hook_setup_finishes() -> io::Result<()> {
        let root = env::temp_dir().join(format!("zenlid consent {}", std::process::id()));
        let path = root.join("config.json");
        let previous = Config::default();
        let mut approved = previous.clone();
        approved.agents.auto_setup = true;
        let lease = save_at(&path, Some(&previous), &approved)?;
        assert!(load_at(&path)?.agents.auto_setup);
        assert!(save_at(&path, Some(&approved), &previous).is_err());
        assert!(load_at(&path)?.agents.auto_setup);
        drop(lease);
        save_at(&path, Some(&approved), &previous)?;
        assert!(!load_at(&path)?.agents.auto_setup);
        fs::remove_dir_all(root)
    }

    #[test]
    fn concurrent_saves_from_one_snapshot_keep_one_update() -> io::Result<()> {
        let root = env::temp_dir().join(format!(
            "zenlid config concurrent {}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock follows the Unix epoch")
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let path = root.join("config.json");
        let previous = Config::default();
        fs::write(&path, serde_json::to_vec(&previous)?)?;

        let start = Arc::new(Barrier::new(3));
        let save = |offset| {
            let path = path.clone();
            let previous = previous.clone();
            let start = Arc::clone(&start);
            thread::spawn(move || {
                let mut changed = previous.clone();
                changed.display.offset_top = offset;
                start.wait();
                save_at(&path, Some(&previous), &changed).is_ok()
            })
        };
        let first = save(21);
        let second = save(42);
        start.wait();

        let first = first
            .join()
            .map_err(|_| io::Error::other("first save thread panicked"))?;
        let second = second
            .join()
            .map_err(|_| io::Error::other("second save thread panicked"))?;
        assert_ne!(first, second, "exactly one concurrent save must succeed");
        let saved = load_at(&path)?;
        assert!(
            [21, 42].contains(&saved.display.offset_top),
            "the winning save must remain intact"
        );
        fs::remove_dir_all(root)
    }

    #[test]
    fn archive_conflicts_and_future_versions_never_overwrite_user_data() -> io::Result<()> {
        let root = env::temp_dir().join(format!(
            "zenlid config 測試 {}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let path = root.join("config.json");
        fs::write(root.join("config.broken.json"), b"older")?;
        fs::write(&path, b"bad")?;
        let original = load_at(&path)?;
        assert!(original.recovered);
        assert_eq!(fs::read(root.join("config.broken.json"))?, b"older");
        assert_eq!(fs::read(root.join("config.broken.1.json"))?, b"bad");
        let mut changed = original.clone();
        changed.display.offset_top = 42;
        save_at(&path, Some(&original), &changed)?;
        assert_eq!(load_at(&path)?.display.offset_top, 42);
        assert!(save_at(&path, Some(&original), &original).is_err());
        assert_eq!(load_at(&path)?.display.offset_top, 42);
        let future = br#"{"version":90,"data":"untouched"}"#;
        fs::write(&path, future)?;
        assert!(load_at(&path)?.read_only());
        assert!(save_at(&path, None, &original).is_err());
        assert_eq!(fs::read(&path)?, future);
        fs::remove_dir_all(root)
    }
}
