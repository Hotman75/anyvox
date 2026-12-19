//! Files earlier versions downloaded to tell voices apart (about 46 MB):
//! nothing uses them any more, they are deleted at start-up.

use std::fs;

use crate::paths::DataDir;

/// Their folder, under the data folder.
pub const FOLDER: &str = "separation";

/// Their names; a download cut short left the same ones with a suffix.
pub const FILES: [&str; 3] = ["onnxruntime.dll", "two-voices.onnx", "voice-prints.onnx"];

/// Deletes them, and their folder once empty; anything else in it is kept.
/// What cannot be deleted now is tried again at the next start.
pub fn remove(dir: &DataDir) {
    let folder = dir.root().join(FOLDER);
    let Ok(entries) = fs::read_dir(&folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if FILES.iter().any(|file| name.starts_with(file)) {
            let _ = fs::remove_file(entry.path());
        }
    }
    let _ = fs::remove_dir(&folder);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> DataDir {
        let root =
            std::env::temp_dir().join(format!("anyvox-store-former-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(FOLDER)).unwrap();
        DataDir::at(root)
    }

    #[test]
    fn the_former_files_go_with_their_folder() {
        let dir = scratch("gone");
        for name in FILES {
            fs::write(dir.root().join(FOLDER).join(name), "x").unwrap();
        }
        fs::write(dir.root().join(FOLDER).join("onnxruntime.dll.part"), "x").unwrap();
        fs::write(dir.settings_path(), "{}").unwrap();
        remove(&dir);
        assert!(!dir.root().join(FOLDER).exists());
        assert!(dir.settings_path().exists());
        // Nothing left to delete: no effect.
        remove(&dir);
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_file_of_the_user_is_kept() {
        let dir = scratch("kept");
        let own = dir.root().join(FOLDER).join("notes.txt");
        fs::write(&own, "x").unwrap();
        remove(&dir);
        assert!(own.exists());
        fs::remove_dir_all(dir.root()).unwrap();
    }
}
