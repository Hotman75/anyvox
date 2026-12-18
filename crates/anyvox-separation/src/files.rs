//! The files needed: ONNX Runtime and, for what is asked ([`Need`]), its
//! model: which ones they are (`data/separation.json`), where they are kept,
//! and their check.
//!
//! They are not part of Anyvox: without them neither is available.
//! Their folder can be written by any program of the user, so they are
//! checked at each use, never once and for all.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// A file accepted only with this content.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Pinned {
    pub(crate) file: String,
    pub(crate) sha256: String,
    /// In bytes.
    pub(crate) size: u64,
    /// Where it is published; `null` while it is not.
    pub(crate) url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PinnedFiles {
    runtime: Pinned,
    model: Pinned,
    prints: Pinned,
}

/// What the files are for. The runtime is the same for all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Two people speaking at once told apart.
    Separation,
    /// Each person recognised by their voice.
    Prints,
}

static PINNED: LazyLock<PinnedFiles> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/separation.json"))
        .expect("data/separation.json is checked by the tests")
});

/// Why a file cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileError {
    /// Missing, or not readable.
    Unreadable,
    /// Not the expected one.
    Untrusted,
}

/// Folder holding the files.
#[derive(Clone, Debug)]
pub struct SeparationFiles {
    folder: PathBuf,
    need: Need,
}

impl SeparationFiles {
    /// The files `need` asks for, kept in `folder`.
    pub fn new(folder: impl Into<PathBuf>, need: Need) -> Self {
        Self {
            folder: folder.into(),
            need,
        }
    }

    /// Both files expected, with where each is published.
    pub(crate) fn pinned(&self) -> [&'static Pinned; 2] {
        let model = match self.need {
            Need::Separation => &PINNED.model,
            Need::Prints => &PINNED.prints,
        };
        [&PINNED.runtime, model]
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether both files are there; their content is not read.
    pub fn are_present(&self) -> bool {
        self.pinned()
            .iter()
            .all(|pinned| self.folder.join(&pinned.file).is_file())
    }

    /// The runtime, proved to be the expected one.
    pub fn runtime(&self) -> Result<CheckedFile, FileError> {
        self.checked(&PINNED.runtime)
    }

    /// The model, proved to be the expected one.
    pub fn model(&self) -> Result<CheckedFile, FileError> {
        self.checked(self.pinned()[1])
    }

    pub(crate) fn checked(&self, pinned: &Pinned) -> Result<CheckedFile, FileError> {
        // A relative path would let Windows look for the library elsewhere.
        let path = std::path::absolute(self.folder.join(&pinned.file))
            .map_err(|_| FileError::Unreadable)?;
        CheckedFile::open(path, &pinned.sha256)
    }
}

/// A file with the expected content, which nothing can change while this
/// value lives.
#[derive(Debug)]
pub struct CheckedFile {
    path: PathBuf,
    bytes: Vec<u8>,
    _locked: File,
}

impl CheckedFile {
    fn open(path: PathBuf, sha256: &str) -> Result<Self, FileError> {
        let mut file = open_locked(&path).map_err(|_| FileError::Unreadable)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|_| FileError::Unreadable)?;
        if hex(&Sha256::digest(&bytes)) != sha256 {
            return Err(FileError::Untrusted);
        }
        Ok(Self {
            path,
            bytes,
            _locked: file,
        })
    }

    /// Absolute path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Content, as checked.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Opens `path` for reading; on Windows others may only read it meanwhile.
fn open_locked(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        options.share_mode(FILE_SHARE_READ);
    }
    options.open(path)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// SHA-256 of `abc`, from FIPS 180-2.
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn the_pinned_files_are_plain_names_with_a_sha_256() {
        for pinned in [&PINNED.runtime, &PINNED.model, &PINNED.prints] {
            assert!(!pinned.file.contains(['/', '\\', ':']));
            assert_eq!(pinned.sha256.len(), 64);
            assert!(
                pinned
                    .sha256
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
            );
            assert!(pinned.size > 0);
            if let Some(url) = &pinned.url {
                assert!(url.starts_with("https://"), "{url}");
            }
        }
    }

    #[test]
    fn present_only_with_both_files() {
        let folder = tempfile::tempdir().unwrap();
        let files = SeparationFiles::new(folder.path(), Need::Separation);
        assert!(!files.are_present());
        fs::write(folder.path().join(&PINNED.runtime.file), "x").unwrap();
        assert!(!files.are_present());
        fs::write(folder.path().join(&PINNED.model.file), "x").unwrap();
        assert!(files.are_present());
        assert_eq!(files.runtime().unwrap_err(), FileError::Untrusted);
        assert_eq!(files.model().unwrap_err(), FileError::Untrusted);
        let prints = SeparationFiles::new(folder.path(), Need::Prints);
        assert!(!prints.are_present(), "the runtime alone is shared");
    }

    #[test]
    fn only_the_expected_content_is_accepted() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("file");
        let open = || CheckedFile::open(path.clone(), ABC);
        assert_eq!(open().unwrap_err(), FileError::Unreadable);
        fs::write(&path, "abd").unwrap();
        assert_eq!(open().unwrap_err(), FileError::Untrusted);
        fs::write(&path, "abc").unwrap();
        assert_eq!(open().unwrap().bytes(), b"abc");
    }

    #[cfg(windows)]
    #[test]
    fn nothing_changes_a_file_in_use() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("file");
        fs::write(&path, "abc").unwrap();
        let checked = CheckedFile::open(path.clone(), ABC).unwrap();
        assert!(fs::write(&path, "abd").is_err());
        assert!(fs::remove_file(&path).is_err());
        drop(checked);
        fs::write(&path, "abd").unwrap();
    }
}
