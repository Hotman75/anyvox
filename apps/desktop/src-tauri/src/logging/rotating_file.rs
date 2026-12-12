//! Append-only file rotated by size: `anyvox.log`, then `anyvox.1.log`
//! (newest) to `anyvox.N.log` (oldest).

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Size at which the current file is rotated.
pub const MAX_BYTES: u64 = 1024 * 1024;

/// Rotated files kept besides the current one.
pub const KEPT_FILES: usize = 3;

/// Log file rotated by size. Write failures are ignored: logging never
/// stops the application.
#[derive(Debug)]
pub struct RotatingFile {
    path: PathBuf,
    max_bytes: u64,
    kept: usize,
    file: Option<File>,
    size: u64,
}

impl RotatingFile {
    /// File at `path`, rotated at [`MAX_BYTES`] keeping [`KEPT_FILES`].
    pub fn new(path: PathBuf) -> Self {
        Self::with_limits(path, MAX_BYTES, KEPT_FILES)
    }

    /// File at `path` with other limits (tests).
    pub fn with_limits(path: PathBuf, max_bytes: u64, kept: usize) -> Self {
        Self {
            path,
            max_bytes,
            kept,
            file: None,
            size: 0,
        }
    }

    /// Appends `line`, rotating first if it would exceed the limit.
    pub fn write_line(&mut self, line: &[u8]) {
        if self.file.is_none() {
            self.open();
        }
        let len = line.len() as u64;
        if self.size > 0 && self.size + len > self.max_bytes {
            self.rotate();
        }
        if let Some(file) = self.file.as_mut()
            && file.write_all(line).is_ok()
        {
            self.size += len;
        }
    }

    /// Flushes the current file.
    pub fn flush(&mut self) {
        if let Some(file) = self.file.as_mut() {
            let _ = file.flush();
        }
    }

    fn open(&mut self) {
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok();
        self.size = self
            .file
            .as_ref()
            .and_then(|file| file.metadata().ok())
            .map_or(0, |meta| meta.len());
    }

    fn truncate(&mut self) {
        self.file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.path)
            .ok();
        self.size = 0;
    }

    fn rotate(&mut self) {
        self.file = None;
        let moved = if self.kept == 0 {
            fs::remove_file(&self.path).is_ok()
        } else {
            let _ = fs::remove_file(numbered(&self.path, self.kept));
            for n in (1..self.kept).rev() {
                let _ = fs::rename(numbered(&self.path, n), numbered(&self.path, n + 1));
            }
            fs::rename(&self.path, numbered(&self.path, 1)).is_ok()
        };
        if moved {
            self.open();
        } else {
            // The file is held elsewhere: start it over rather than rotating
            // again on every line (which would wipe the numbered files).
            self.truncate();
        }
    }
}

/// `dir/name.N.ext` for `dir/name.ext`.
fn numbered(path: &Path, n: usize) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = match path.extension() {
        Some(ext) => format!("{stem}.{n}.{}", ext.to_string_lossy()),
        None => format!("{stem}.{n}"),
    };
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("anyvox-desktop-log-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn rotates_and_keeps_a_bounded_number_of_files() {
        let dir = scratch("rotate");
        let path = dir.join("anyvox.log");
        let mut file = RotatingFile::with_limits(path.clone(), 10, 2);
        for line in ["aaaaaaaa\n", "bbbbbbbb\n", "cccccccc\n", "dddddddd\n"] {
            file.write_line(line.as_bytes());
        }
        file.flush();
        drop(file);
        assert_eq!(fs::read_to_string(&path).unwrap(), "dddddddd\n");
        assert_eq!(
            fs::read_to_string(dir.join("anyvox.1.log")).unwrap(),
            "cccccccc\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("anyvox.2.log")).unwrap(),
            "bbbbbbbb\n"
        );
        assert!(!dir.join("anyvox.3.log").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn appends_to_an_existing_file() {
        let dir = scratch("append");
        let path = dir.join("anyvox.log");
        RotatingFile::with_limits(path.clone(), 100, 1).write_line(b"one\n");
        RotatingFile::with_limits(path.clone(), 100, 1).write_line(b"two\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn numbered_names_keep_the_extension() {
        assert_eq!(
            numbered(Path::new("C:\\logs\\anyvox.log"), 2),
            Path::new("C:\\logs\\anyvox.2.log")
        );
    }
}
