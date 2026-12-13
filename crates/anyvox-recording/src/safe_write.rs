//! Writing a WAV file through a temporary file, never over an existing file
//! unless asked. The name is checked before anything is created; samples
//! are converted and written block by block, with no copy of the whole
//! recording.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::error::{RecordingError, RecordingErrorCode};
use crate::publish::{create_temp, publish, remove_temp, temp_path};
use crate::taken::is_taken;
use crate::target_name::check_target;
use crate::wav_format::{MAX_DATA_LEN, f32_to_i16, wav_header};

/// Samples converted per write to the disk (64 KiB of bytes).
const BLOCK_SAMPLES: usize = 32 * 1024;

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
    write_wav_chunks(path, &[samples], sample_rate, policy)
}

/// Saves 16-bit samples held in several pieces (written in order, as one
/// recording) as a mono WAV file at `path`, without joining them first.
pub fn write_wav_chunks(
    path: &Path,
    chunks: &[&[i16]],
    sample_rate: u32,
    policy: OverwritePolicy,
) -> Result<(), RecordingError> {
    let count = chunks.iter().map(|chunk| chunk.len()).sum();
    write(path, count, sample_rate, policy, |out| {
        let mut block = Vec::with_capacity(BLOCK_SAMPLES * 2);
        for chunk in chunks {
            for part in chunk.chunks(BLOCK_SAMPLES) {
                write_block(out, &mut block, part.iter().copied())?;
            }
        }
        Ok(())
    })
}

/// Saves float samples (-1.0..=1.0, saturated beyond) as a 16-bit mono WAV file.
pub fn write_wav_f32(
    path: &Path,
    samples: &[f32],
    sample_rate: u32,
    policy: OverwritePolicy,
) -> Result<(), RecordingError> {
    write(path, samples.len(), sample_rate, policy, |out| {
        let mut block = Vec::with_capacity(BLOCK_SAMPLES * 2);
        for part in samples.chunks(BLOCK_SAMPLES) {
            write_block(out, &mut block, part.iter().copied().map(f32_to_i16))?;
        }
        Ok(())
    })
}

/// Converts `samples` to little-endian bytes in `block`, then writes them
/// at once.
fn write_block(
    out: &mut fs::File,
    block: &mut Vec<u8>,
    samples: impl Iterator<Item = i16>,
) -> io::Result<()> {
    block.clear();
    for sample in samples {
        block.extend_from_slice(&sample.to_le_bytes());
    }
    out.write_all(block)
}

fn write(
    path: &Path,
    count: usize,
    sample_rate: u32,
    policy: OverwritePolicy,
    samples: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> Result<(), RecordingError> {
    check_target(path)?;
    if sample_rate == 0 {
        return Err(RecordingError::new(RecordingErrorCode::InvalidSampleRate));
    }
    let data_len = count as u64 * 2;
    if data_len > MAX_DATA_LEN {
        return Err(RecordingError::new(RecordingErrorCode::TooLong));
    }
    // Early answer only: the publication refuses an existing file anyway.
    if policy == OverwritePolicy::Refuse && is_taken(path) {
        return Err(RecordingError::new(RecordingErrorCode::Exists));
    }

    let temp = temp_path(path);
    let mut file = create_temp(&temp)?;
    let filled = fill(&mut file, sample_rate, data_len as u32, samples);
    // Closed before it moves or is removed (Windows keeps an open file).
    drop(file);
    let result = filled.and_then(|()| publish(&temp, path, policy));
    if result.is_err() {
        remove_temp(&temp);
    }
    Ok(result?)
}

fn fill(
    file: &mut fs::File,
    sample_rate: u32,
    data_len: u32,
    samples: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    file.write_all(&wav_header(sample_rate, data_len))?;
    samples(file)?;
    file.sync_all()
}
