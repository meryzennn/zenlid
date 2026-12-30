//! The files that travel at the end of the installer.
//!
//! Layout: the program, then for every file its length, the length of its name, its name and
//! its content. The size of the program and `MAGIC` come last.

use std::io::{self, Error, ErrorKind};

const MAGIC: [u8; 8] = *b"ZENLID\x00\x01";

#[derive(Debug, Default, PartialEq)]
pub struct Payload<'a> {
    /// The program without any files.
    pub program: &'a [u8],
    pub files: Vec<(&'a str, &'a [u8])>,
}

/// Only plain names, so nothing can be written outside of the folder.
fn plain(name: &str) -> bool {
    let known = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    !name.is_empty() && !name.starts_with('.') && name.chars().all(known)
}

pub fn pack(program: &[u8], files: &[(&str, &[u8])]) -> io::Result<Vec<u8>> {
    let program = read(program)?.program;
    let mut out = program.to_vec();
    for (name, content) in files {
        let length = u8::try_from(name.len()).ok().filter(|_| plain(name));
        let length = length.ok_or_else(|| Error::other(format!("Unusable name: {name}")))?;
        out.extend_from_slice(&(content.len() as u64).to_le_bytes());
        out.push(length);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(content);
    }
    out.extend_from_slice(&(program.len() as u64).to_le_bytes());
    out.extend_from_slice(&MAGIC);
    Ok(out)
}

/// Splits a program into itself and its files. Without a mark at the end it has none.
pub fn read(bytes: &[u8]) -> io::Result<Payload<'_>> {
    let Some(rest) = bytes.strip_suffix(&MAGIC) else {
        return Ok(Payload {
            program: bytes,
            files: Vec::new(),
        });
    };
    split(rest).ok_or_else(|| {
        let reason = "This installer is incomplete. Download it again.";
        Error::new(ErrorKind::InvalidData, reason)
    })
}

fn number(bytes: &[u8; 8]) -> Option<usize> {
    usize::try_from(u64::from_le_bytes(*bytes)).ok()
}

fn split(bytes: &[u8]) -> Option<Payload<'_>> {
    let (rest, size) = bytes.split_last_chunk::<8>()?;
    let (program, mut rest) = rest.split_at_checked(number(size)?)?;
    let mut files = Vec::new();
    while !rest.is_empty() {
        let (length, after) = rest.split_first_chunk::<8>()?;
        let (name, after) = after.split_first()?;
        let (name, after) = after.split_at_checked(usize::from(*name))?;
        let (content, after) = after.split_at_checked(number(length)?)?;
        let name = std::str::from_utf8(name).ok().filter(|name| plain(name))?;
        files.push((name, content));
        rest = after;
    }
    Some(Payload { program, files })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_survive_packing_and_a_second_packing_replaces_them() {
        let files: [(&str, &[u8]); 2] = [("zenlid.exe", b"app"), ("LICENSE.txt", b"")];
        let packed = pack(b"setup", &files).unwrap();
        let payload = read(&packed).unwrap();
        assert_eq!(
            (payload.program, &payload.files[..]),
            (&b"setup"[..], &files[..])
        );
        let again = pack(&packed, &files[..1]).unwrap();
        assert_eq!(read(&again).unwrap().files, files[..1]);
        assert_eq!(read(b"setup").unwrap().files, []);
    }

    #[test]
    fn damaged_installers_and_paths_are_refused() {
        let packed = pack(b"setup", &[("a", b"content")]).unwrap();
        for cut in 1..packed.len() - MAGIC.len() {
            let mut damaged = packed[..packed.len() - MAGIC.len() - cut].to_vec();
            damaged.extend_from_slice(&MAGIC);
            assert!(read(&damaged).is_err(), "{cut}");
        }
        for name in ["", "..", r"..\a", "a/b", "c:x", ".hidden"] {
            assert!(pack(b"setup", &[(name, b"")]).is_err(), "{name}");
        }
    }
}
