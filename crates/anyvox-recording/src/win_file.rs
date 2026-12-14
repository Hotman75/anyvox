//! The two Windows calls `std` does not offer: moving a file without ever
//! replacing the destination, and clearing the hidden attribute.

#![allow(unsafe_code)]

use std::ffi::OsStr;
use std::io;
use std::iter;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL, GetFileAttributesW, MOVEFILE_WRITE_THROUGH,
    MoveFileExW, SetFileAttributesW,
};
use windows::core::PCWSTR;

/// Attribute given to the temporary file when it is created.
pub(crate) const HIDDEN: u32 = FILE_ATTRIBUTE_HIDDEN.0;

/// Moves `from` to `to` on the same volume; fails with
/// [`io::ErrorKind::AlreadyExists`] when `to` exists (no
/// `MOVEFILE_REPLACE_EXISTING`), in one step: nothing can appear at `to`
/// between a check and the move.
pub(crate) fn move_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    let from = wide(extended(from)?.as_os_str());
    let to = wide(extended(to)?.as_os_str());
    // SAFETY: both strings are NUL-terminated and outlive the call.
    unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(to_io)
}

/// Makes `path` visible again (before it is published): only the hidden
/// attribute goes, the others (archive...) stay.
pub(crate) fn clear_hidden(path: &Path) -> io::Result<()> {
    let path = wide(extended(path)?.as_os_str());
    // SAFETY: the string is NUL-terminated and outlives the call.
    let current = unsafe { GetFileAttributesW(PCWSTR(path.as_ptr())) };
    if current == u32::MAX {
        return Err(io::Error::last_os_error());
    }
    let kept = current & !FILE_ATTRIBUTE_HIDDEN.0;
    // `NORMAL` is only valid alone: it stands for "no attribute".
    let attributes = if kept == 0 {
        FILE_ATTRIBUTE_NORMAL.0
    } else {
        kept
    };
    // SAFETY: the string is NUL-terminated and outlives the call.
    unsafe {
        SetFileAttributesW(
            PCWSTR(path.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(attributes),
        )
    }
    .map_err(to_io)
}

/// `path` as an absolute `\\?\` path (`\\?\UNC\` for a share), which
/// Windows accepts beyond `MAX_PATH`. Device paths are left as they are.
fn extended(path: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let text: Vec<u16> = absolute.as_os_str().encode_wide().collect();
    let prefix = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    if text.starts_with(&prefix(r"\\?\")) || text.starts_with(&prefix(r"\\.\")) {
        return Ok(absolute);
    }
    let mut out = Vec::with_capacity(text.len() + 8);
    if text.starts_with(&prefix(r"\\")) {
        out.extend(prefix(r"\\?\UNC\"));
        out.extend(&text[2..]);
    } else {
        out.extend(prefix(r"\\?\"));
        out.extend(&text);
    }
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&out)))
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(iter::once(0)).collect()
}

/// The Win32 error behind `error`, so its kind (`AlreadyExists`,
/// `PermissionDenied`...) is known; never a path.
fn to_io(error: windows::core::Error) -> io::Error {
    let code = error.code().0;
    // HRESULT_FROM_WIN32: facility 7, the Win32 code in the low word.
    if (code as u32) & 0xFFFF_0000 == 0x8007_0000 {
        io::Error::from_raw_os_error(code & 0xFFFF)
    } else {
        io::Error::from_raw_os_error(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::windows::fs::MetadataExt;

    #[test]
    fn paths_get_the_extended_prefix() {
        assert_eq!(
            extended(Path::new(r"C:\a\b.wav")).unwrap(),
            PathBuf::from(r"\\?\C:\a\b.wav")
        );
        assert_eq!(
            extended(Path::new(r"\\server\share\b.wav")).unwrap(),
            PathBuf::from(r"\\?\UNC\server\share\b.wav")
        );
        assert_eq!(
            extended(Path::new(r"\\?\C:\a.wav")).unwrap(),
            PathBuf::from(r"\\?\C:\a.wav")
        );
    }

    #[test]
    fn long_paths_move_and_unhide_and_keep_the_archive_bit() {
        let mut folder = std::env::temp_dir().join(format!("anyvox-long-{}", std::process::id()));
        let root = folder.clone();
        while folder.as_os_str().len() < 300 {
            folder.push("d".repeat(40));
        }
        fs::create_dir_all(&folder).unwrap();
        let from = folder.join("temp.wav");
        let to = folder.join("final.wav");
        fs::write(&from, b"x").unwrap();
        let hidden_archive = FILE_ATTRIBUTE_HIDDEN.0 | 0x20;
        let long = extended(&from).unwrap();
        let wide_from = wide(long.as_os_str());
        // SAFETY: NUL-terminated string living through the call.
        unsafe {
            SetFileAttributesW(
                PCWSTR(wide_from.as_ptr()),
                windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(hidden_archive),
            )
        }
        .unwrap();
        clear_hidden(&from).unwrap();
        let attributes = fs::metadata(&from).unwrap().file_attributes();
        assert_eq!(attributes & FILE_ATTRIBUTE_HIDDEN.0, 0);
        assert_eq!(attributes & 0x20, 0x20);
        move_without_replacing(&from, &to).unwrap();
        assert!(to.exists() && !from.exists());
        fs::write(&from, b"y").unwrap();
        let error = move_without_replacing(&from, &to).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        fs::remove_dir_all(&root).unwrap();
    }
}
