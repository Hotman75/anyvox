//! Saving a recording as a WAV file (PCM 16-bit, mono), written by hand.
//!
//! This crate knows nothing of the engine: the caller hands over samples, a
//! sample rate (24 000 Hz expected) and a destination.

mod error;
mod file_name;
mod publish;
mod safe_write;
mod taken;
mod target_name;
mod wav_format;
#[cfg(windows)]
mod win_file;

pub use error::{RecordingError, RecordingErrorCode};
pub use file_name::{RecordingStamp, default_file_name, unique_file_name};
pub use safe_write::{OverwritePolicy, write_wav_chunks, write_wav_f32, write_wav_i16};
pub use taken::is_taken;
pub use wav_format::{WAV_HEADER_LEN, f32_to_i16, wav_header};
