//! The temporary file a recording is written to, and how it takes the
//! destination's name once complete.
//!
//! The temporary file sits next to the destination (same volume, so the
//! move is a rename), named `.<name>.<pid>.<n>.tmp`, and is created hidden
//! on Windows (the leading dot hides it elsewhere), so an interrupted save
//! does not leave a visible half-written file. It is made visible again
//! just before it takes the destination's name.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::safe_write::OverwritePolicy;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Temporary name next to `path`, unique to this process and write.
pub(crate) fn temp_path(path: &Path) -> PathBuf {
    let mut name = OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    let serial = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    name.push(format!(".{}.{serial}.tmp", std::process::id()));
    path.with_file_name(name)
}

/// Creates the temporary file; never opens one already there.
pub(crate) fn create_temp(temp: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.attributes(crate::win_file::HIDDEN);
    }
    options.open(temp)
}

/// Drops the temporary file after a failure. A file that stays is logged
/// (never its path): the user may find it hidden next to the destination.
pub(crate) fn remove_temp(temp: &Path) {
    if let Err(error) = fs::remove_file(temp)
        && error.kind() != io::ErrorKind::NotFound
    {
        log::warn!("temporary recording file not removed: {:?}", error.kind());
    }
}

/// Gives the complete temporary file the destination's name, replacing an
/// existing file only under [`OverwritePolicy::Replace`]; otherwise fails
/// with [`io::ErrorKind::AlreadyExists`] even if the file appeared since
/// it was checked.
pub(crate) fn publish(temp: &Path, path: &Path, policy: OverwritePolicy) -> io::Result<()> {
    #[cfg(windows)]
    crate::win_file::clear_hidden(temp)?;
    match policy {
        OverwritePolicy::Replace => fs::rename(temp, path),
        OverwritePolicy::Refuse => publish_without_replacing(temp, path),
    }
}

/// One atomic move that refuses an existing destination.
#[cfg(windows)]
fn publish_without_replacing(temp: &Path, path: &Path) -> io::Result<()> {
    crate::win_file::move_without_replacing(temp, path)
}

/// A hard link, refused when the destination exists, then the temporary
/// name dropped. Without links on that file system, a copy into a file
/// created only if absent (`rename` would replace here).
#[cfg(not(windows))]
fn publish_without_replacing(temp: &Path, path: &Path) -> io::Result<()> {
    match fs::hard_link(temp, path) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => return Err(err),
        Err(_) => {
            let mut target = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)?;
            let copied =
                io::copy(&mut fs::File::open(temp)?, &mut target).and_then(|_| target.sync_all());
            if let Err(err) = copied {
                drop(target);
                let _ = fs::remove_file(path);
                return Err(err);
            }
        }
    }
    remove_temp(temp);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn refusing_never_replaces_a_file_that_appeared_meanwhile() {
        let dir = std::env::temp_dir().join(format!("anyvox-rec-publish-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("late.wav");
        let temp = temp_path(&path);
        create_temp(&temp).unwrap().write_all(b"new").unwrap();
        // Appears after any early check.
        fs::write(&path, b"precious").unwrap();
        let err = publish(&temp, &path, OverwritePolicy::Refuse).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"precious");
        publish(&temp, &path, OverwritePolicy::Replace).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert!(!temp.exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
