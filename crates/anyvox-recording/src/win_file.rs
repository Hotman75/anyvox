//! The two Windows calls `std` does not offer: moving a file without ever
//! replacing the destination, and clearing the hidden attribute.

#![allow(unsafe_code)]

use std::ffi::OsStr;
use std::io;
use std::iter;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    SetFileAttributesW,
};
use windows::core::PCWSTR;

/// Attribute given to the temporary file when it is created.
pub(crate) const HIDDEN: u32 = FILE_ATTRIBUTE_HIDDEN.0;

/// Moves `from` to `to` on the same volume; fails with
/// [`io::ErrorKind::AlreadyExists`] when `to` exists (no
/// `MOVEFILE_REPLACE_EXISTING`), in one step: nothing can appear at `to`
/// between a check and the move.
pub(crate) fn move_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    let from = wide(from.as_os_str());
    let to = wide(to.as_os_str());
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

/// Makes `path` a plain visible file again (before it is published).
pub(crate) fn clear_hidden(path: &Path) -> io::Result<()> {
    let path = wide(path.as_os_str());
    // SAFETY: the string is NUL-terminated and outlives the call.
    unsafe { SetFileAttributesW(PCWSTR(path.as_ptr()), FILE_ATTRIBUTE_NORMAL) }.map_err(to_io)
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
