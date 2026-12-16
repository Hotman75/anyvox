//! VB-Audio's package: which one it is, where it is shipped, and its check.
//!
//! The folder of Anyvox can be written without administrator rights, so the
//! package is checked before every run, never once and for all.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::CableError;

/// Folder of the package, next to the program.
const FOLDER: &str = "vb-cable";

/// The only package accepted, shared with the script that downloads it
/// (`scripts/release/Get-VbCable.ps1`).
#[derive(Debug, Deserialize)]
struct Pinned {
    file: String,
    sha256: String,
}

static PINNED: LazyLock<Pinned> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../installer/vb-cable.json"))
        .expect("installer/vb-cable.json is checked by the tests")
});

/// Where the package is shipped, for a program installed in `folder`.
pub fn path_in(folder: &Path) -> PathBuf {
    folder.join(FOLDER).join(&PINNED.file)
}

/// The package's bytes, once proved to be the pinned ones. What is used next
/// is these bytes, never the file again.
pub fn read_verified(path: &Path) -> Result<Vec<u8>, CableError> {
    read_matching(path, &PINNED.sha256)
}

fn read_matching(path: &Path, sha256: &str) -> Result<Vec<u8>, CableError> {
    let bytes = fs::read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => CableError::NotShipped,
        _ => CableError::Failed,
    })?;
    if hex(&Sha256::digest(&bytes)) == sha256 {
        Ok(bytes)
    } else {
        log::warn!("vb-cable: package refused, not the expected one");
        Err(CableError::Untrusted)
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SHA-256 of `abc`, from FIPS 180-2.
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn the_pinned_package_is_a_plain_file_name_with_a_sha_256() {
        assert!(PINNED.file.ends_with(".zip"));
        assert!(!PINNED.file.contains(['/', '\\']));
        assert_eq!(PINNED.sha256.len(), 64);
        assert!(
            PINNED
                .sha256
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        );
    }

    #[test]
    fn the_installer_puts_the_package_where_it_is_looked_for() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../../installer/vb-cable.conf.json")).unwrap();
        let source = format!("installer/{FOLDER}/{}", PINNED.file);
        let target = format!("{FOLDER}/{}", PINNED.file);
        assert_eq!(config["bundle"]["resources"][source], target);
    }

    #[test]
    fn only_the_expected_bytes_are_accepted() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("package.zip");
        assert_eq!(read_matching(&path, ABC), Err(CableError::NotShipped));
        fs::write(&path, "abc").unwrap();
        assert_eq!(read_matching(&path, ABC), Ok(b"abc".to_vec()));
        fs::write(&path, "abd").unwrap();
        assert_eq!(read_matching(&path, ABC), Err(CableError::Untrusted));
        assert_eq!(read_verified(&path), Err(CableError::Untrusted));
    }
}
