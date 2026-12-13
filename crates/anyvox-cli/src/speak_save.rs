//! Saving the "speak" recording as a WAV file, never over an existing one.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyvox_core::pipeline::recording::RecordedAudio;
use anyvox_recording::{OverwritePolicy, RecordingError, write_wav_i16};

/// `path`, or `name (2).wav`, `name (3).wav`... beside it while it exists.
pub fn unique_path(path: &Path) -> PathBuf {
    if !taken(path) {
        return path.to_path_buf();
    }
    let stem = path.file_stem().map(OsString::from).unwrap_or_default();
    let extension = path.extension().map(OsString::from);
    (2u32..)
        .map(|n| {
            let mut name = stem.clone();
            name.push(format!(" ({n})"));
            if let Some(extension) = &extension {
                name.push(".");
                name.push(extension);
            }
            path.with_file_name(name)
        })
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| path.to_path_buf())
}

fn taken(path: &Path) -> bool {
    // An unreadable folder counts as free: the save itself reports the error.
    path.try_exists().unwrap_or(false)
}

/// Writes `recorded` to `path` or to a numbered name beside it; returns the
/// path written.
pub fn save(recorded: &RecordedAudio, path: &Path) -> Result<PathBuf, RecordingError> {
    let target = unique_path(path);
    write_wav_i16(
        &target,
        &recorded.to_vec(),
        RecordedAudio::SAMPLE_RATE,
        OverwritePolicy::Refuse,
    )?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_existing_file_is_never_taken() {
        let dir = std::env::temp_dir().join(format!("anyvox-cli-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let wanted = dir.join("voice.wav");
        assert_eq!(unique_path(&wanted), wanted);
        std::fs::write(&wanted, b"x").unwrap();
        assert_eq!(unique_path(&wanted), dir.join("voice (2).wav"));
        std::fs::write(dir.join("voice (2).wav"), b"x").unwrap();
        assert_eq!(unique_path(&wanted), dir.join("voice (3).wav"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
