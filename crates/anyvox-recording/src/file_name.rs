//! Pre-filled recording names such as `Anyvox 13-12 14h05.wav`.

use std::path::Path;

/// Local date and time of the recording, given by the caller (no clock here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingStamp {
    /// Day of the month, 1 to 31.
    pub day: u8,
    /// Month, 1 to 12.
    pub month: u8,
    /// Hour, 0 to 23.
    pub hour: u8,
    /// Minute, 0 to 59.
    pub minute: u8,
}

/// `Anyvox DD-MM HHhMM.wav` for `stamp`.
pub fn default_file_name(stamp: RecordingStamp) -> String {
    format!(
        "Anyvox {:02}-{:02} {:02}h{:02}.wav",
        stamp.day, stamp.month, stamp.hour, stamp.minute
    )
}

/// Like [`default_file_name`], with ` (2)`, ` (3)`... before the extension
/// while the name already exists in `dir`.
pub fn unique_file_name(dir: &Path, stamp: RecordingStamp) -> String {
    let first = default_file_name(stamp);
    if !taken(dir, &first) {
        return first;
    }
    let stem = first.strip_suffix(".wav").unwrap_or(&first);
    (2u32..)
        .map(|n| format!("{stem} ({n}).wav"))
        .find(|name| !taken(dir, name))
        .unwrap_or(first)
}

fn taken(dir: &Path, name: &str) -> bool {
    // An unreadable folder counts as free: the save itself reports the error.
    dir.join(name).try_exists().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const STAMP: RecordingStamp = RecordingStamp {
        day: 13,
        month: 12,
        hour: 14,
        minute: 5,
    };

    #[test]
    fn default_name_is_padded() {
        assert_eq!(default_file_name(STAMP), "Anyvox 13-12 14h05.wav");
        let early = RecordingStamp {
            day: 3,
            month: 1,
            hour: 0,
            minute: 0,
        };
        assert_eq!(default_file_name(early), "Anyvox 03-01 00h00.wav");
    }

    #[test]
    fn existing_names_get_a_suffix() {
        let dir = std::env::temp_dir().join(format!("anyvox-rec-names-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(unique_file_name(&dir, STAMP), "Anyvox 13-12 14h05.wav");
        fs::write(dir.join("Anyvox 13-12 14h05.wav"), b"").unwrap();
        assert_eq!(unique_file_name(&dir, STAMP), "Anyvox 13-12 14h05 (2).wav");
        fs::write(dir.join("Anyvox 13-12 14h05 (2).wav"), b"").unwrap();
        assert_eq!(unique_file_name(&dir, STAMP), "Anyvox 13-12 14h05 (3).wav");
        fs::remove_dir_all(&dir).unwrap();
    }
}
