//! The package unpacked in a new folder, held unchanged while the setup
//! program runs.
//!
//! That program runs as administrator and loads what lies next to it, from a
//! folder the user's other programs can write to. So every file is opened
//! without sharing writing nor deletion, the folder and its files become read
//! only (a library cannot be planted while Windows asks for the permission),
//! and only then is everything compared with the package.
//!
//! This is no absolute barrier: a program of the same user that opens the
//! folder between its creation and its first restriction, the very next
//! step, or that alters Anyvox itself, is not stopped.
//!
//! Were Anyvox killed meanwhile, the folder would stay, and only an
//! administrator could delete it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Cursor, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_READ, FILE_SHARE_READ,
    FILE_SHARE_WRITE,
};
use zip::ZipArchive;

use super::CableError;
use super::access::{CHANGE_ACCESS, give_back, make_fillable, make_read_only};

/// Setup program for 64-bit Windows, ARM64 included (VB-Audio's manual).
const PROGRAM: &str = "VBCABLE_Setup_x64.exe";

/// The unpacked package; dropped, its files are released then deleted.
#[derive(Debug)]
pub struct Unpacked {
    // Before the folder: fields are dropped in order, and what is still held
    // cannot be deleted.
    held: Vec<File>,
    /// Gives the folder back when dropped, so that it can be deleted.
    _lock: FolderLock,
    folder: TempDir,
}

impl Unpacked {
    /// Unpacks `package`, whose bytes are already checked.
    pub fn new(package: &[u8]) -> Result<Self, CableError> {
        let files = read_files(package).map_err(|error| failed(&error))?;
        // The real path: a link on the way could be turned elsewhere later.
        let parent = fs::canonicalize(std::env::temp_dir()).map_err(|error| failed(&error))?;
        let folder = tempfile::Builder::new()
            .prefix("anyvox-vb-cable-")
            .tempdir_in(plain(&parent))
            .map_err(|error| failed(&error))?;
        let lock = FolderLock::open(folder.path()).map_err(|error| failed(&error))?;
        let mut held = Vec::with_capacity(files.len());
        for (name, content) in &files {
            let path = folder.path().join(name);
            held.push(write_and_hold(&path, content).map_err(|error| failed(&error))?);
        }
        lock.close().map_err(|error| failed(&error))?;
        let mut unpacked = Self {
            held,
            _lock: lock,
            folder,
        };
        unpacked.check(&files)?;
        Ok(unpacked)
    }

    /// The setup program.
    pub fn program(&self) -> PathBuf {
        self.folder.path().join(PROGRAM)
    }

    /// The folder it runs in.
    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    /// The folder is the one created, with the package's files as they are
    /// in it, and nothing else. Checked once the folder is locked.
    fn check(&mut self, files: &[(String, Vec<u8>)]) -> Result<(), CableError> {
        let real = fs::canonicalize(self.folder()).map_err(|error| failed(&error))?;
        let mut as_expected = plain(&real) == self.folder();
        for (file, (_, content)) in self.held.iter_mut().zip(files) {
            let mut found = Vec::with_capacity(content.len());
            file.read_to_end(&mut found)
                .map_err(|error| failed(&error))?;
            as_expected &= found == *content;
        }
        // The held files cannot go away: more entries means one was added.
        let entries = fs::read_dir(self.folder())
            .map_err(|error| failed(&error))?
            .count();
        if as_expected && entries == files.len() {
            Ok(())
        } else {
            log::warn!("vb-cable: unpacked package changed by another program");
            Err(CableError::Untrusted)
        }
    }
}

/// The folder, kept open: its rights are given back through the same handle,
/// the only one left that may do it, so that it can be deleted.
#[derive(Debug)]
struct FolderLock(File);

impl FolderLock {
    /// Opens the folder itself, not what a link put in its place leads to.
    /// From here on, its access can only be changed through this handle.
    fn open(folder: &Path) -> io::Result<Self> {
        let lock = OpenOptions::new()
            .access_mode(FILE_GENERIC_READ.0 | CHANGE_ACCESS)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(folder)
            .map(Self)?;
        make_fillable(&lock.0)?;
        Ok(lock)
    }

    /// From here on, only an administrator can add a file.
    fn close(&self) -> io::Result<()> {
        make_read_only(&self.0)
    }
}

impl Drop for FolderLock {
    fn drop(&mut self) {
        if let Err(error) = give_back(&self.0) {
            log::warn!("vb-cable: folder left behind: {:?}", error.kind());
        }
    }
}

/// Writes a new file, then opens it so that nobody can change it any more,
/// even after Anyvox is closed. It must be closed in between: Windows does
/// not run a program still open for writing.
fn write_and_hold(path: &Path, content: &[u8]) -> io::Result<File> {
    File::create_new(path)?.write_all(content)?;
    let file = OpenOptions::new()
        .access_mode(FILE_GENERIC_READ.0 | CHANGE_ACCESS)
        .share_mode(FILE_SHARE_READ.0)
        .open(path)?;
    make_read_only(&file)?;
    Ok(file)
}

/// `path` without the `\\\\?\\` of a canonical path, which older programs do
/// not understand; kept as it is when it cannot do without.
fn plain(path: &Path) -> PathBuf {
    path.to_str()
        .and_then(|text| text.strip_prefix(r"\\?\"))
        .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
        .map_or_else(|| path.to_owned(), PathBuf::from)
}

/// Every file of the package, which has no folder; the setup program must be
/// one of them.
fn read_files(package: &[u8]) -> io::Result<Vec<(String, Vec<u8>)>> {
    let mut archive = ZipArchive::new(Cursor::new(package))?;
    let mut files = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name()?.into_owned();
        if name.contains(['/', '\\', ':']) || name.starts_with('.') {
            return Err(io::Error::other("unexpected entry in the package"));
        }
        let mut content = Vec::new();
        entry.read_to_end(&mut content)?;
        files.push((name, content));
    }
    if files.iter().any(|(name, _)| name == PROGRAM) {
        Ok(files)
    } else {
        Err(io::Error::other("no setup program in the package"))
    }
}

/// Logs the kind only: the text may hold the user's folder.
fn failed(error: &io::Error) -> CableError {
    log::warn!("vb-cable: package not unpacked: {:?}", error.kind());
    CableError::Failed
}

#[cfg(test)]
mod tests {
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::super::without_admin::WithoutAdmin;
    use super::*;

    fn package(files: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in files {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn holds_the_files_then_deletes_them() {
        let _rights = WithoutAdmin::new();
        let unpacked =
            Unpacked::new(&package(&[(PROGRAM, "setup"), ("driver.inf", "inf")])).unwrap();
        let folder = unpacked.folder().to_owned();
        assert_eq!(fs::read_to_string(unpacked.program()).unwrap(), "setup");
        assert!(fs::write(unpacked.program(), "other").is_err());
        assert!(fs::remove_file(folder.join("driver.inf")).is_err());
        assert!(fs::rename(&folder, folder.with_extension("moved")).is_err());
        drop(unpacked);
        assert!(!folder.exists());
    }

    #[test]
    fn nothing_can_be_added_next_to_the_program() {
        let _rights = WithoutAdmin::new();
        let unpacked = Unpacked::new(&package(&[(PROGRAM, "setup")])).unwrap();
        let planted = unpacked.folder().join("version.dll");
        assert!(fs::write(&planted, "planted").is_err());
        assert!(fs::create_dir(unpacked.folder().join("sub")).is_err());
        assert!(!planted.exists());
    }

    #[test]
    fn a_folder_being_filled_cannot_be_opened_to_change_its_access() {
        let _rights = WithoutAdmin::new();
        let folder = tempfile::tempdir().unwrap();
        let open = |access| {
            OpenOptions::new()
                .access_mode(access)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
                .open(folder.path())
        };
        assert!(open(CHANGE_ACCESS).is_ok());
        let lock = FolderLock::open(folder.path()).unwrap();
        assert!(open(FILE_GENERIC_READ.0).is_ok());
        assert!(open(CHANGE_ACCESS).is_err());
        fs::write(folder.path().join("added"), "still possible").unwrap();
        lock.close().unwrap();
        assert!(fs::write(folder.path().join("late"), "").is_err());
        drop(lock);
        folder.close().unwrap();
    }

    #[test]
    fn refuses_what_does_not_come_from_the_package() {
        let files = |name: &str, content: &str| vec![(name.to_owned(), content.into())];
        let mut unpacked = Unpacked::new(&package(&[(PROGRAM, "setup")])).unwrap();
        // Already read to its end: the content no longer matches.
        assert_eq!(
            unpacked.check(&files(PROGRAM, "setup")),
            Err(CableError::Untrusted)
        );
        let mut more = files(PROGRAM, "");
        assert_eq!(unpacked.check(&more), Ok(()));
        more.push(("other".into(), Vec::new()));
        assert_eq!(unpacked.check(&more), Err(CableError::Untrusted));
    }

    #[test]
    fn plain_paths_keep_their_drive() {
        assert_eq!(plain(Path::new(r"\\?\C:\Temp")), Path::new(r"C:\Temp"));
        assert_eq!(
            plain(Path::new(r"\\?\UNC\server\x")),
            Path::new(r"\\?\UNC\server\x")
        );
    }

    #[test]
    fn refuses_a_package_with_folders_or_without_the_program() {
        for files in [
            &[(PROGRAM, "setup"), ("../out.txt", "x")][..],
            &[(PROGRAM, "setup"), ("sub/file.txt", "x")][..],
            &[("readme.txt", "x")][..],
        ] {
            assert_eq!(
                Unpacked::new(&package(files)).unwrap_err(),
                CableError::Failed
            );
        }
        assert_eq!(Unpacked::new(b"not a zip").unwrap_err(), CableError::Failed);
    }
}
