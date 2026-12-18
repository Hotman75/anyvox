//! The files of an option put in their folder, from where they are published.
//!
//! This module does no network access: the caller opens each address. Where a
//! file comes from proves nothing; only its content does. It gets its name
//! once complete and checked: before that it is a `.part` file, which nothing
//! reads.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::files::{Pinned, SeparationFiles, hex};

/// Bytes read at once: also how often the progress is told.
const CHUNK: usize = 64 * 1024;

/// Added to the name of a file not complete yet.
pub const PART_SUFFIX: &str = ".part";

/// Why the files are not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallError {
    /// Not published, no answer, or cut halfway.
    Unreachable,
    /// What came is not the expected file.
    Untrusted,
    /// No room left on the disk.
    DiskFull,
    /// The folder or the file could not be written.
    NotWritten,
    /// Given up by the user.
    Cancelled,
}

/// Where the content of a file comes from.
pub trait FileSource {
    /// The content at `url`, at most `max_bytes` of it.
    fn open(&self, url: &str, max_bytes: u64) -> Result<Box<dyn Read + Send>, InstallError>;
}

/// Follows an installation, and may end it.
pub trait Watch {
    /// `done` bytes out of `total` are there.
    fn progress(&mut self, done: u64, total: u64);
    /// Whether the user gave up.
    fn is_cancelled(&self) -> bool;
}

/// What those of `files` not there yet weigh, in bytes, or all of them when
/// none is missing; `None` while they are not published.
pub fn download_size(files: &SeparationFiles) -> Option<u64> {
    let pinned = files.pinned();
    let missing: Vec<_> = pinned
        .into_iter()
        .filter(|file| !files.folder().join(&file.file).is_file())
        .collect();
    let missing = published_size(&missing).filter(|size| *size > 0);
    published_size(&pinned).map(|all| missing.unwrap_or(all))
}

/// Puts in place those of `files` which are not there as expected. Blocking.
pub fn install(
    files: &SeparationFiles,
    source: &dyn FileSource,
    watch: &mut dyn Watch,
) -> Result<(), InstallError> {
    install_all(files, &files.pinned(), source, watch)
}

fn published_size(pinned: &[&Pinned]) -> Option<u64> {
    pinned
        .iter()
        .map(|file| file.url.as_ref().map(|_| file.size))
        .sum()
}

fn install_all(
    files: &SeparationFiles,
    pinned: &[&Pinned],
    source: &dyn FileSource,
    watch: &mut dyn Watch,
) -> Result<(), InstallError> {
    let total = published_size(pinned).ok_or(InstallError::Unreachable)?;
    fs::create_dir_all(files.folder()).map_err(|error| not_written(&error))?;
    let mut done = 0;
    for file in pinned {
        if files.checked(file).is_err() {
            let part = files.folder().join(format!("{}{PART_SUFFIX}", file.file));
            let fetched = fetch(file, &part, source, &mut |written| {
                watch.progress(done + written, total);
                !watch.is_cancelled()
            })
            .and_then(|()| {
                fs::rename(&part, files.folder().join(&file.file))
                    .map_err(|error| not_written(&error))
            });
            if let Err(error) = fetched {
                // Nothing reads it, and the next attempt writes over it.
                let _ = fs::remove_file(&part);
                return Err(error);
            }
        }
        done += file.size;
        watch.progress(done, total);
    }
    Ok(())
}

/// Writes `file` to `part` and checks it. `go_on` is told the bytes written,
/// and answers whether to go on.
fn fetch(
    file: &Pinned,
    part: &Path,
    source: &dyn FileSource,
    go_on: &mut dyn FnMut(u64) -> bool,
) -> Result<(), InstallError> {
    let url = file.url.as_ref().ok_or(InstallError::Unreachable)?;
    if !go_on(0) {
        return Err(InstallError::Cancelled);
    }
    // One byte more than expected is enough to know it is another file.
    let mut content = source.open(url, file.size + 1)?.take(file.size + 1);
    let mut out = File::create(part).map_err(|error| not_written(&error))?;
    let mut hash = Sha256::new();
    let mut chunk = vec![0; CHUNK];
    let mut written = 0;
    loop {
        let read = match content.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(InstallError::Unreachable),
        };
        hash.update(&chunk[..read]);
        out.write_all(&chunk[..read])
            .map_err(|error| not_written(&error))?;
        written += read as u64;
        if !go_on(written.min(file.size)) {
            return Err(InstallError::Cancelled);
        }
    }
    if written < file.size {
        return Err(InstallError::Unreachable);
    }
    if written > file.size || hex(&hash.finalize()) != file.sha256 {
        return Err(InstallError::Untrusted);
    }
    out.sync_all().map_err(|error| not_written(&error))
}

fn not_written(error: &io::Error) -> InstallError {
    if error.kind() == io::ErrorKind::StorageFull {
        InstallError::DiskFull
    } else {
        InstallError::NotWritten
    }
}

#[cfg(test)]
mod tests;
