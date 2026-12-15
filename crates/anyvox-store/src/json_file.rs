//! Reading and atomically replacing a JSON file.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Why a JSON file could not be read or written. Kept inside the crate: callers
/// map it to an [`ErrorCode`](anyvox_core::error::ErrorCode).
#[derive(Debug)]
pub(crate) enum JsonFileError {
    /// File system failure.
    Io,
    /// The file exists but is not the expected JSON.
    Malformed,
}

impl From<io::Error> for JsonFileError {
    fn from(_: io::Error) -> Self {
        Self::Io
    }
}

/// Reads and parses `path`; `Ok(None)` if the file does not exist.
pub(crate) fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, JsonFileError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.into()),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| JsonFileError::Malformed)
}

/// Bytes of `path`, or `None` if it is missing, unreadable or over
/// `max_bytes`. The read itself is bounded: one byte past the limit is enough
/// to refuse a file that is too large, even one growing while it is read.
pub(crate) fn read_bounded(path: &Path, max_bytes: usize) -> Option<Vec<u8>> {
    let limit = u64::try_from(max_bytes).ok()?.saturating_add(1);
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(limit)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= max_bytes).then_some(bytes)
}

/// Writes `value` to `path` through a temporary file renamed over the target,
/// so a crash never leaves a half-written file. Creates the parent folder.
pub(crate) fn write_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), JsonFileError> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|_| JsonFileError::Malformed)?;
    bytes.push(b'\n');
    write_bytes_atomic(path, &bytes)
}

/// Writes `bytes` to `path` as [`write_atomic`] does, for a document the
/// caller already holds as text (checked before).
pub(crate) fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), JsonFileError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    write_through(&temp_path(path), path, bytes)
}

/// Writes `bytes` to the new file `temp`, then renames it over `path`.
/// `temp` must not exist: a file (or link) already there is never written
/// through nor removed.
fn write_through(temp: &Path, path: &Path, bytes: &[u8]) -> Result<(), JsonFileError> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temp)?;
    let written = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(temp);
    }
    written.map_err(Into::into)
}

/// Distinguishes the temporary files of concurrent writes in this process.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Temporary file next to `path`, unique to this process (its id) and to this
/// write (a counter), so two instances or two threads never share one.
fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    let serial = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    name.push(format!(".{}.{serial}.tmp", std::process::id()));
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Sample {
        n: u32,
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("anyvox-store-json-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn missing_file_reads_as_none() {
        let dir = scratch("missing");
        assert!(read::<Sample>(&dir.join("x.json")).unwrap().is_none());
    }

    #[test]
    fn writes_then_replaces() {
        let dir = scratch("replace");
        let path = dir.join("x.json");
        write_atomic(&path, &Sample { n: 1 }).unwrap();
        write_atomic(&path, &Sample { n: 2 }).unwrap();
        assert_eq!(read::<Sample>(&path).unwrap(), Some(Sample { n: 2 }));
        let leftovers = fs::read_dir(&dir)
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().ends_with(".tmp")
            })
            .count();
        assert_eq!(leftovers, 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn temporary_names_are_unique_per_process_and_write() {
        let path = Path::new("dir").join("x.json");
        let first = temp_path(&path);
        let second = temp_path(&path);
        assert_ne!(first, second);
        let name = first.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with(&format!("x.json.{}.", std::process::id())));
        assert!(name.ends_with(".tmp"));
    }

    #[test]
    fn concurrent_writes_do_not_collide() {
        let dir = scratch("concurrent");
        let path = dir.join("x.json");
        std::thread::scope(|scope| {
            for n in 0..8 {
                let path = &path;
                // A rename racing another one may be refused by the system;
                // what matters is that no write corrupts or reuses another's
                // temporary file.
                scope.spawn(move || {
                    let _ = write_atomic(path, &Sample { n });
                });
            }
        });
        assert!(read::<Sample>(&path).unwrap().is_some());
        let leftovers = fs::read_dir(&dir)
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().ends_with(".tmp")
            })
            .count();
        assert_eq!(leftovers, 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_existing_temporary_file_is_left_alone() {
        let dir = scratch("existing-temp");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.json");
        let temp = dir.join("x.json.tmp");
        fs::write(&temp, b"someone else's").unwrap();
        assert!(matches!(
            write_through(&temp, &path, b"{}"),
            Err(JsonFileError::Io)
        ));
        assert_eq!(fs::read(&temp).unwrap(), b"someone else's");
        assert!(!path.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn garbage_is_malformed() {
        let dir = scratch("garbage");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.json");
        fs::write(&path, b"{ not json").unwrap();
        assert!(matches!(
            read::<Sample>(&path),
            Err(JsonFileError::Malformed)
        ));
        fs::remove_dir_all(&dir).unwrap();
    }
}
