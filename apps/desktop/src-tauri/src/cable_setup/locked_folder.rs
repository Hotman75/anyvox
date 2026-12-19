//! A new folder in the user's temporary files, held from the instant it
//! exists: no other program can turn it into a link to elsewhere or move it.
//! Its access is locked by the very next call: only a program of the same
//! user that opens it between the two could change its access later.

#![allow(unsafe_code)]

use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows::Wdk::Storage::FileSystem::{
    FILE_CREATE, FILE_DIRECTORY_FILE, FILE_SYNCHRONOUS_IO_NONALERT, NtCreateFile,
};
use windows::Win32::Foundation::{HANDLE, OBJ_CASE_INSENSITIVE, UNICODE_STRING};
use windows::Win32::Storage::FileSystem::{
    FILE_ACCESS_RIGHTS, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_READ, FILE_SHARE_READ,
    GETFINALPATHNAMEBYHANDLE_FLAGS, GetFinalPathNameByHandleW,
};
use windows::Win32::System::IO::IO_STATUS_BLOCK;
use windows::core::PWSTR;

use super::access::{CHANGE_ACCESS, Descriptor, give_back, make_fillable, make_read_only};

/// Folders created so far: the clock alone may read the same twice in a row.
static CREATED: AtomicU32 = AtomicU32::new(0);

/// The folder, kept open; deleted with its content when dropped.
#[derive(Debug)]
pub struct LockedFolder {
    /// Can still change the folder's access, which its locks deny to anyone
    /// who opens it from then on; there until the folder is dropped.
    handle: Option<File>,
    path: PathBuf,
}

impl LockedFolder {
    /// Creates the folder. Files can be added until [`Self::close`].
    pub fn create() -> io::Result<Self> {
        // The real path: a link on the way could be turned elsewhere later.
        let parent = fs::canonicalize(std::env::temp_dir())?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let count = CREATED.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(
            "anyvox-vb-cable-{}-{now}-{count}",
            std::process::id()
        ));
        let folder = Self {
            handle: Some(create_open(&path)?),
            path: plain(&path),
        };
        make_fillable(folder.handle()?)?;
        Ok(folder)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// From here on, only an administrator can add a file.
    pub fn close(&self) -> io::Result<()> {
        make_read_only(self.handle()?)
    }

    /// Whether the folder really is where its path says.
    pub fn is_in_place(&self) -> io::Result<bool> {
        Ok(real_path(self.handle()?)? == self.path)
    }

    fn handle(&self) -> io::Result<&File> {
        self.handle
            .as_ref()
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }
}

impl Drop for LockedFolder {
    fn drop(&mut self) {
        let Some(handle) = self.handle.take() else {
            return;
        };
        if let Err(error) = give_back(&handle) {
            log::warn!("vb-cable: folder still locked: {:?}", error.kind());
        }
        // Held, the folder could not be deleted.
        drop(handle);
        if let Err(error) = fs::remove_dir_all(&self.path) {
            log::warn!("vb-cable: folder left behind: {:?}", error.kind());
        }
    }
}

/// Where an open file or folder really is.
pub fn real_path(file: &File) -> io::Result<PathBuf> {
    let mut buffer = vec![0; 1024];
    loop {
        // SAFETY: the file is open and the buffer's length goes with it.
        let length = unsafe {
            GetFinalPathNameByHandleW(
                HANDLE(file.as_raw_handle()),
                &mut buffer,
                GETFINALPATHNAMEBYHANDLE_FLAGS(0),
            )
        } as usize;
        if length == 0 {
            return Err(io::Error::last_os_error());
        }
        if length < buffer.len() {
            return Ok(plain(Path::new(&OsString::from_wide(&buffer[..length]))));
        }
        // Too short: `length` is what it takes.
        buffer.resize(length + 1, 0);
    }
}

/// Creates the folder and opens it in one call: `CreateDirectoryW` would leave
/// an instant when it could be replaced.
/// Sharing reading only keeps others from moving it or deleting it; adding
/// files needs no such opening. Its access keeps them from making it a link.
fn create_open(path: &Path) -> io::Result<File> {
    let mut name = native(path)?;
    let bytes = u16::try_from(name.len() * 2).map_err(|_| io::ErrorKind::InvalidFilename)?;
    let name = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: PWSTR(name.as_mut_ptr()),
    };
    let descriptor = Descriptor::new_folder()?;
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        ObjectName: &raw const name,
        Attributes: OBJ_CASE_INSENSITIVE,
        SecurityDescriptor: descriptor.as_raw().0.cast_const().cast(),
        ..Default::default()
    };
    let mut handle = HANDLE::default();
    let mut status = IO_STATUS_BLOCK::default();
    // SAFETY: the name and the descriptor outlive the call; the handle it
    // returns, only on success, gets a single owner.
    unsafe {
        NtCreateFile(
            &raw mut handle,
            FILE_ACCESS_RIGHTS(FILE_GENERIC_READ.0 | CHANGE_ACCESS),
            &raw const attributes,
            &raw mut status,
            None,
            FILE_ATTRIBUTE_NORMAL,
            FILE_SHARE_READ,
            FILE_CREATE,
            FILE_DIRECTORY_FILE | FILE_SYNCHRONOUS_IO_NONALERT,
            None,
            0,
        )
        .ok()?;
        Ok(File::from_raw_handle(handle.0))
    }
}

/// A canonical path (`\\?\C:\…`) as the system itself writes it (`\??\C:\…`).
fn native(path: &Path) -> io::Result<Vec<u16>> {
    let mut name: Vec<u16> = path.as_os_str().encode_wide().collect();
    let canonical: Vec<u16> = r"\\?\".encode_utf16().collect();
    if !name.starts_with(&canonical) {
        return Err(io::ErrorKind::InvalidFilename.into());
    }
    name[1] = u16::from(b'?');
    Ok(name)
}

/// `path` without the `\\?\` of a canonical path, which older programs do
/// not understand; kept as it is when it cannot do without.
fn plain(path: &Path) -> PathBuf {
    path.to_str()
        .and_then(|text| text.strip_prefix(r"\\?\"))
        .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
        .map_or_else(|| path.to_owned(), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;

    use windows::Win32::Storage::FileSystem::{
        DELETE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_WRITE_ATTRIBUTES,
        FILE_WRITE_DATA, WRITE_OWNER,
    };

    use super::super::without_admin::WithoutAdmin;
    use super::*;

    /// Making the folder a link takes one of the first two rights.
    const TO_ALTER: [u32; 5] = [
        FILE_WRITE_DATA.0,
        FILE_WRITE_ATTRIBUTES.0,
        DELETE.0,
        CHANGE_ACCESS,
        WRITE_OWNER.0,
    ];

    fn open(path: &Path, access: u32) -> io::Result<File> {
        OpenOptions::new()
            .access_mode(access)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)
    }

    #[test]
    fn nobody_else_can_alter_the_folder() {
        let _rights = WithoutAdmin::new();
        let folder = LockedFolder::create().unwrap();
        for closed in [false, true] {
            if closed {
                folder.close().unwrap();
            }
            assert!(open(folder.path(), FILE_GENERIC_READ.0).is_ok());
            for access in TO_ALTER {
                assert!(
                    open(folder.path(), access).is_err(),
                    "{access:#x}, closed: {closed}"
                );
            }
            assert!(fs::rename(folder.path(), folder.path().with_extension("moved")).is_err());
            assert!(folder.is_in_place().unwrap());
        }
    }

    #[test]
    fn files_can_be_added_until_closed_and_are_read_only_from_birth() {
        let _rights = WithoutAdmin::new();
        let folder = LockedFolder::create().unwrap();
        let added = folder.path().join("added");
        fs::write(&added, "content").unwrap();
        for access in TO_ALTER {
            assert!(open(&added, access).is_err(), "{access:#x}");
        }
        assert!(fs::create_dir(folder.path().join("sub")).is_err());
        folder.close().unwrap();
        assert!(fs::write(folder.path().join("late"), "").is_err());
        assert_eq!(fs::read_to_string(&added).unwrap(), "content");
        let path = folder.path().to_owned();
        drop(folder);
        assert!(!path.exists());
    }

    #[test]
    fn an_existing_folder_is_never_taken_over() {
        let existing = tempfile::tempdir().unwrap();
        let path = fs::canonicalize(existing.path()).unwrap();
        assert!(create_open(&path).is_err());
    }

    #[test]
    fn plain_paths_keep_their_drive() {
        assert_eq!(plain(Path::new(r"\\?\C:\Temp")), Path::new(r"C:\Temp"));
        assert_eq!(
            plain(Path::new(r"\\?\UNC\server\x")),
            Path::new(r"\\?\UNC\server\x")
        );
    }
}
