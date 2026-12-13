//! Writing a WAV file through a temporary file, never over an existing file
//! unless asked.

use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{RecordingError, RecordingErrorCode};
use crate::wav_format::{MAX_DATA_LEN, f32_to_i16, wav_header};

/// What to do when the destination file already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwritePolicy {
    /// Fail with the `exists` code and leave the file untouched.
    Refuse,
    /// Replace the existing file.
    Replace,
}

/// Saves 16-bit samples as a mono WAV file at `path`.
pub fn write_wav_i16(
    path: &Path,
    samples: &[i16],
    sample_rate: u32,
    policy: OverwritePolicy,
) -> Result<(), RecordingError> {
    write(path, samples.len(), sample_rate, policy, |i| samples[i])
}

/// Saves float samples (-1.0..=1.0, saturated beyond) as a 16-bit mono WAV file.
pub fn write_wav_f32(
    path: &Path,
    samples: &[f32],
    sample_rate: u32,
    policy: OverwritePolicy,
) -> Result<(), RecordingError> {
    write(path, samples.len(), sample_rate, policy, |i| {
        f32_to_i16(samples[i])
    })
}

fn write(
    path: &Path,
    count: usize,
    sample_rate: u32,
    policy: OverwritePolicy,
    sample: impl Fn(usize) -> i16,
) -> Result<(), RecordingError> {
    if sample_rate == 0 {
        return Err(RecordingError::new(RecordingErrorCode::InvalidSampleRate));
    }
    let data_len = count as u64 * 2;
    if data_len > MAX_DATA_LEN {
        return Err(RecordingError::new(RecordingErrorCode::TooLong));
    }
    if policy == OverwritePolicy::Refuse && path.try_exists().unwrap_or(false) {
        return Err(RecordingError::new(RecordingErrorCode::Exists));
    }

    let temp = temp_path(path);
    // `create_new`: a file already at the temporary name is never touched.
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = fill_and_publish(file, &temp, path, policy, sample_rate, count, sample);
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn fill_and_publish(
    file: fs::File,
    temp: &Path,
    path: &Path,
    policy: OverwritePolicy,
    sample_rate: u32,
    count: usize,
    sample: impl Fn(usize) -> i16,
) -> Result<(), RecordingError> {
    let mut out = BufWriter::with_capacity(64 * 1024, file);
    out.write_all(&wav_header(sample_rate, (count * 2) as u32))?;
    for i in 0..count {
        out.write_all(&sample(i).to_le_bytes())?;
    }
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    drop(file);
    match policy {
        OverwritePolicy::Replace => fs::rename(temp, path)?,
        OverwritePolicy::Refuse => publish_without_replacing(temp, path)?,
    }
    Ok(())
}

/// Puts `temp` at `path` failing if `path` appeared meanwhile: a hard link is
/// refused when the target exists, then the temporary name is dropped. On a
/// file system without links, falls back to a plain rename (which also
/// refuses an existing target on Windows).
fn publish_without_replacing(temp: &Path, path: &Path) -> io::Result<()> {
    match fs::hard_link(temp, path) {
        Ok(()) => {
            let _ = fs::remove_file(temp);
            Ok(())
        }
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Err(err),
        Err(_) => {
            if path.try_exists().unwrap_or(false) {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            fs::rename(temp, path)
        }
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Hidden temporary file next to `path`, unique to this process and write.
fn temp_path(path: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    let serial = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    name.push(format!(".{}.{serial}.tmp", std::process::id()));
    path.with_file_name(name)
}
