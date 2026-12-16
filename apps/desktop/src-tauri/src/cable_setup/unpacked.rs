//! The package unpacked in a new folder, held unchanged while the setup
//! program runs.
//!
//! That program runs as administrator and loads what lies next to it, from a
//! place the user's other programs can write to. So the folder is held
//! and locked (`locked_folder`), every file is opened without sharing writing nor
//! deletion, nothing can be added once they are all there (a library cannot
//! be planted while Windows asks for the permission), and only then is
//! everything compared with the package.
//!
//! This is no absolute barrier: a program of the same user that opens the
//! folder between its creation and its first restriction, the very next
//! call, or that alters Anyvox itself, is not stopped.
//!
//! The protection also lasts only as long as Anyvox runs. Were it closed or
//! killed meanwhile, the folder would stay, and only an administrator could
//! delete it; but nothing would hold it in place any more, and the user's
//! rights over the temporary files are enough to move it and put another one
//! there before the permission is given.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Cursor, Read, Seek, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
use zip::ZipArchive;

use super::CableError;
use super::locked_folder::{LockedFolder, real_path};

/// Setup program for 64-bit Windows, ARM64 included (VB-Audio's manual).
const PROGRAM: &str = "VBCABLE_Setup_x64.exe";

/// The unpacked package; dropped, its files are released then deleted.
#[derive(Debug)]
pub struct Unpacked {
    // Before the folder: fields are dropped in order, and what is still held
    // cannot be deleted.
    held: Vec<File>,
    folder: LockedFolder,
}

impl Unpacked {
    /// Unpacks `package`, whose bytes are already checked.
    pub fn new(package: &[u8]) -> Result<Self, CableError> {
        let files = read_files(package).map_err(|error| failed(&error))?;
        let mut unpacked = Self::write(&files).map_err(|error| failed(&error))?;
        if unpacked.holds(&files).map_err(|error| failed(&error))? {
            Ok(unpacked)
        } else {
            log::warn!("vb-cable: unpacked package changed by another program");
            Err(CableError::Untrusted)
        }
    }

    fn write(files: &[(String, Vec<u8>)]) -> io::Result<Self> {
        let mut unpacked = Self {
            held: Vec::with_capacity(files.len()),
            folder: LockedFolder::create()?,
        };
        for (name, content) in files {
            let file = write_and_hold(&unpacked.folder().join(name), content)?;
            unpacked.held.push(file);
        }
        unpacked.folder.close()?;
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

    /// Whether the folder is the one created, with `files` as they are in the
    /// package, and nothing else. Only lasts once the folder is closed.
    fn holds(&mut self, files: &[(String, Vec<u8>)]) -> io::Result<bool> {
        if !self.folder.is_in_place()? || self.held.len() != files.len() {
            return Ok(false);
        }
        for (file, (name, content)) in self.held.iter_mut().zip(files) {
            let mut found = Vec::with_capacity(content.len());
            file.rewind()?;
            file.read_to_end(&mut found)?;
            if found != *content || real_path(file)? != self.folder.path().join(name) {
                return Ok(false);
            }
        }
        let mut present = fs::read_dir(self.folder.path())?
            .map(|entry| Ok(entry?.file_name()))
            .collect::<io::Result<Vec<_>>>()?;
        let mut expected: Vec<_> = files.iter().map(|(name, _)| OsString::from(name)).collect();
        present.sort();
        expected.sort();
        Ok(present == expected)
    }
}

/// Writes a new file, then opens it so that nobody can delete it any more. It
/// must be closed in between: Windows does not run a program still open for
/// writing. Nobody can write to it meanwhile: the folder sees to that.
fn write_and_hold(path: &Path, content: &[u8]) -> io::Result<File> {
    File::create_new(path)?.write_all(content)?;
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(path)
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

    fn owned(files: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
        files
            .iter()
            .map(|(name, content)| ((*name).into(), (*content).into()))
            .collect()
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
    fn refuses_what_does_not_come_from_the_package() {
        let written = owned(&[(PROGRAM, "setup"), ("driver.inf", "inf")]);
        let mut unpacked = Unpacked::write(&written).unwrap();
        assert!(unpacked.holds(&written).unwrap());
        for other in [
            &[(PROGRAM, "other"), ("driver.inf", "inf")][..],
            &[(PROGRAM, "setup"), ("renamed.inf", "inf")][..],
            &[(PROGRAM, "setup")][..],
        ] {
            assert!(!unpacked.holds(&owned(other)).unwrap());
        }
    }

    #[test]
    fn refuses_a_file_added_while_the_folder_was_filled() {
        let folder = LockedFolder::create().unwrap();
        let program = write_and_hold(&folder.path().join(PROGRAM), b"setup").unwrap();
        let mut unpacked = Unpacked {
            held: vec![program],
            folder,
        };
        let written = owned(&[(PROGRAM, "setup")]);
        assert!(unpacked.holds(&written).unwrap());
        fs::write(unpacked.folder().join("version.dll"), "planted").unwrap();
        unpacked.folder.close().unwrap();
        assert!(!unpacked.holds(&written).unwrap());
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
