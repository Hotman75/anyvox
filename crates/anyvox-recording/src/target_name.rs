//! Checks the destination before anything is created: a file name Windows
//! accepts as a plain file (no alternate data stream, no device name).

use std::path::Path;

use crate::error::{RecordingError, RecordingErrorCode};

/// Characters Windows refuses in a file name (`:` would also name an
/// alternate data stream of another file).
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Device names Windows reserves, with or without an extension.
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "COM¹", "COM²", "COM³", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8",
    "LPT9", "LPT¹", "LPT²", "LPT³", "CONIN$", "CONOUT$",
];

/// Fails with [`RecordingErrorCode::InvalidName`] unless `path` ends with a
/// file name usable as a plain file.
pub(crate) fn check_target(path: &Path) -> Result<(), RecordingError> {
    let invalid = || RecordingError::new(RecordingErrorCode::InvalidName);
    if path.as_os_str().to_string_lossy().contains('\0') {
        return Err(invalid());
    }
    let name = path.file_name().ok_or_else(invalid)?;
    // A name that is not Unicode cannot be checked: refused.
    let name = name.to_str().ok_or_else(invalid)?;
    if is_valid_file_name(name) {
        Ok(())
    } else {
        Err(invalid())
    }
}

/// Whether Windows takes `name` as a plain file name.
fn is_valid_file_name(name: &str) -> bool {
    if name
        .chars()
        .any(|c| c.is_control() || FORBIDDEN.contains(&c))
    {
        return false;
    }
    // Windows drops trailing spaces and dots: `a.wav.` is `a.wav`, `...` is
    // nothing.
    let kept = name.trim_end_matches([' ', '.']);
    if kept.is_empty() {
        return false;
    }
    // `nul.wav` and `NUL .wav` are the device too.
    let base = kept.split('.').next().unwrap_or(kept).trim_end_matches(' ');
    !RESERVED
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(base))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(path: &str) -> Option<RecordingErrorCode> {
        check_target(Path::new(path)).err().map(|e| e.code())
    }

    #[test]
    fn plain_names_pass() {
        for ok in [
            "Anyvox 13-12 14h05.wav",
            "C:\\folder\\talk.wav",
            "console.wav",
            "CONx.wav",
            "COM10.wav",
            "LPT0.wav",
            ".hidden.wav",
        ] {
            assert_eq!(code(ok), None, "{ok}");
        }
    }

    #[test]
    fn streams_and_forbidden_characters_are_refused() {
        for bad in [
            "C:\\folder\\talk.wav:stream",
            "talk<1>.wav",
            "a|b.wav",
            "what?.wav",
            "star*.wav",
            "quote\".wav",
            "tab\t.wav",
        ] {
            assert_eq!(code(bad), Some(RecordingErrorCode::InvalidName), "{bad}");
        }
    }

    #[test]
    fn reserved_names_are_refused_whatever_the_case() {
        for bad in [
            "CON",
            "con.wav",
            "Nul.wav",
            "aux.tar.wav",
            "PRN .wav",
            "com1.wav",
            "LPT9.wav",
            "com¹.wav",
            "CONIN$",
            "conout$.wav",
            "nul. ",
            "C:\\folder\\Con.wav",
        ] {
            assert_eq!(code(bad), Some(RecordingErrorCode::InvalidName), "{bad}");
        }
    }

    #[test]
    fn missing_or_empty_names_are_refused() {
        for bad in ["", "C:\\", "...", " . ", "a\0b.wav"] {
            assert_eq!(code(bad), Some(RecordingErrorCode::InvalidName), "{bad:?}");
        }
    }
}
