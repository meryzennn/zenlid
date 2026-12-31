//! Reads SQLite databases of other programs, never writing, through the copy that is part of
//! Windows.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    mem,
    path::Path,
    ptr, slice,
    sync::LazyLock,
};

use windows::{
    Win32::{
        Foundation::HMODULE,
        System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    },
    core::{PCSTR, s, w},
};

const OK: c_int = 0;
const ROW: c_int = 100;
const DONE: c_int = 101;
const OPEN_READONLY: c_int = 0x1;
const OPEN_URI: c_int = 0x40;
/// How long to wait for a program that locks its database.
const BUSY_MS: c_int = 500;

type Close = unsafe extern "system" fn(*mut c_void) -> c_int;

/// The functions of `winsqlite3.dll` that Zenlid needs, with their documented signatures.
struct Api {
    open: unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int,
    close: Close,
    busy_timeout: unsafe extern "system" fn(*mut c_void, c_int) -> c_int,
    prepare: unsafe extern "system" fn(
        *mut c_void,
        *const c_char,
        c_int,
        *mut *mut c_void,
        *mut *const c_char,
    ) -> c_int,
    step: Close,
    finalize: Close,
    column_blob: unsafe extern "system" fn(*mut c_void, c_int) -> *const c_void,
    column_bytes: unsafe extern "system" fn(*mut c_void, c_int) -> c_int,
}

/// Loaded with the first database and kept until the end.
static API: LazyLock<Option<Api>> = LazyLock::new(|| {
    // SAFETY: The name is a constant, and only the folder of Windows is searched.
    let module =
        unsafe { LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
    // SAFETY: Each field has the type of the function with that name in the SQLite interface,
    // which stays the same in all of version 3. The module is never unloaded.
    unsafe {
        Some(Api {
            open: function(module, s!("sqlite3_open_v2"))?,
            close: function(module, s!("sqlite3_close_v2"))?,
            busy_timeout: function(module, s!("sqlite3_busy_timeout"))?,
            prepare: function(module, s!("sqlite3_prepare_v2"))?,
            step: function(module, s!("sqlite3_step"))?,
            finalize: function(module, s!("sqlite3_finalize"))?,
            column_blob: function(module, s!("sqlite3_column_blob"))?,
            column_bytes: function(module, s!("sqlite3_column_bytes"))?,
        })
    }
});

/// # Safety
///
/// `F` must be the type of a function pointer that matches the named function.
unsafe fn function<F: Copy>(module: HMODULE, name: PCSTR) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    // SAFETY: The module is loaded and the name ends with a zero.
    let address = unsafe { GetProcAddress(module, name) }?;
    // SAFETY: Both are function pointers of the same size, and the caller vouches for the type.
    Some(unsafe { mem::transmute_copy(&address) })
}

/// Whether another program may have the database open.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Follows its locks and its write-ahead log.
    Shared,
    /// Nothing changes meanwhile. Without this, SQLite would leave a log and an index of it
    /// next to a database that has none.
    Still,
}

pub struct Database {
    api: &'static Api,
    handle: *mut c_void,
}

impl Database {
    pub fn open(path: &Path, access: Access) -> Option<Self> {
        let api = API.as_ref()?;
        let uri = uri(path, access)?;
        let mut database = Self {
            api,
            handle: ptr::null_mut(),
        };
        // SAFETY: The name ends with a zero and the handle is writable. Null asks for the
        // default file system.
        let code = unsafe {
            (api.open)(
                uri.as_ptr(),
                &mut database.handle,
                OPEN_READONLY | OPEN_URI,
                ptr::null(),
            )
        };
        // A failure also leaves a handle, which drops here.
        if code != OK {
            return None;
        }
        // SAFETY: The database is open.
        unsafe { (api.busy_timeout)(database.handle, BUSY_MS) };
        Some(database)
    }

    /// Passes on the first column of every row, where NULL is empty. Returns false if the query
    /// failed or `row` ended it.
    pub fn rows(&self, query: &CStr, mut row: impl FnMut(&[u8]) -> bool) -> bool {
        let api = self.api;
        let mut statement = ptr::null_mut();
        // SAFETY: The database is open, the query ends with a zero and the output is writable.
        let code = unsafe {
            (api.prepare)(
                self.handle,
                query.as_ptr(),
                -1,
                &mut statement,
                ptr::null_mut(),
            )
        };
        if code != OK {
            return false;
        }
        let done = loop {
            // SAFETY: The statement is prepared, and only this loop uses it.
            match unsafe { (api.step)(statement) } {
                ROW => {}
                code => break code == DONE,
            }
            // SAFETY: There is a current row with at least one column. SQLite asks for the
            // pointer before the size.
            let (data, size) = unsafe {
                let data = (api.column_blob)(statement, 0);
                (data, (api.column_bytes)(statement, 0))
            };
            let value = match usize::try_from(size) {
                Ok(size) if size > 0 && !data.is_null() => {
                    // SAFETY: The value stays until the next step, and `row` cannot keep it.
                    unsafe { slice::from_raw_parts(data.cast(), size) }
                }
                _ => &[],
            };
            if !row(value) {
                break false;
            }
        };
        // SAFETY: The statement ends here and is not used again.
        unsafe { (api.finalize)(statement) };
        done
    }
}

impl Drop for Database {
    fn drop(&mut self) {
        // SAFETY: The handle is owned, all its statements have ended, and null does nothing.
        unsafe { (self.api.close)(self.handle) };
    }
}

fn uri(path: &Path, access: Access) -> Option<CString> {
    let mut uri = String::from("file:///");
    for byte in path.to_str()?.bytes() {
        match byte {
            b'\\' => uri.push('/'),
            b'%' | b'?' | b'#' | 0x80.. => uri.push_str(&format!("%{byte:02X}")),
            _ => uri.push(byte.into()),
        }
    }
    if access == Access::Still {
        uri.push_str("?immutable=1");
    }
    CString::new(uri).ok()
}

/// Creates a database for a test. The connection stays open until the returned value drops.
#[cfg(test)]
pub fn create(path: &Path, script: &str) -> Database {
    const OPEN_CREATE: c_int = 0x2 | 0x4;
    let api = API.as_ref().expect("winsqlite3.dll is part of Windows");
    let name = CString::new(path.to_str().expect("a Unicode path")).expect("no zero in a path");
    let mut database = Database {
        api,
        handle: ptr::null_mut(),
    };
    // SAFETY: As in `Database::open`.
    let code = unsafe {
        (api.open)(
            name.as_ptr(),
            &mut database.handle,
            OPEN_CREATE,
            ptr::null(),
        )
    };
    assert_eq!(code, OK);
    for query in script.split_terminator(';') {
        let query = CString::new(query).expect("no zero in a query");
        assert!(database.rows(&query, |_| true), "{query:?}");
    }
    database
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs};

    #[test]
    fn reads_without_a_trace_and_beside_a_writer() {
        let folder = env::temp_dir().join(format!("zenlid sqlite %23#ä {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("a.db");
        let read = |access| {
            let mut found = Vec::new();
            let database = Database::open(&path, access).unwrap();
            let done = database.rows(c"SELECT data FROM t ORDER BY id", |row| {
                found.push(row.to_vec());
                true
            });
            (done, found)
        };
        let writer = create(
            &path,
            "PRAGMA journal_mode=WAL;CREATE TABLE t(id INTEGER PRIMARY KEY, data BLOB);\
             INSERT INTO t(data) VALUES (x'00ff'), (NULL)",
        );
        // An open write holds up no reader, and is not seen before it ends.
        assert!(writer.rows(c"BEGIN IMMEDIATE", |_| true));
        assert!(writer.rows(c"INSERT INTO t(data) VALUES (x'01')", |_| true));
        assert_eq!(read(Access::Shared), (true, vec![vec![0, 255], vec![]]));
        assert!(writer.rows(c"COMMIT", |_| true));
        assert_eq!(read(Access::Shared).1.len(), 3);
        drop(writer);

        assert_eq!(read(Access::Still).1.len(), 3);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);

        let database = Database::open(&path, Access::Still).unwrap();
        assert!(!database.rows(c"SELECT data FROM missing", |_| true));
        assert!(!database.rows(c"SELECT data FROM t", |_| false));
        assert!(!database.rows(c"DELETE FROM t", |_| true));
        drop(database);
        assert!(Database::open(&folder.join("none.db"), Access::Shared).is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
