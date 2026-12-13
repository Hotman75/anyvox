//! Whether a name is already used in a folder.

use std::fs;
use std::path::Path;

/// Whether something already holds `path`: a file, a folder, or a link,
/// even one pointing nowhere (`try_exists` would call a dangling link
/// free, and writing there would follow it). An unreadable folder counts
/// as free: the save itself reports the error.
pub fn is_taken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_and_folders_are_taken() {
        let dir = std::env::temp_dir().join(format!("anyvox-rec-taken-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(is_taken(&dir));
        assert!(!is_taken(&dir.join("free.wav")));
        fs::write(dir.join("used.wav"), b"").unwrap();
        assert!(is_taken(&dir.join("used.wav")));
        fs::remove_dir_all(&dir).unwrap();
    }
}
