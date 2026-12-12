//! Which records reach the log file.

use log::{Level, LevelFilter};

/// Most verbose level kept for Anyvox's own crates.
#[cfg(debug_assertions)]
const OWN_LEVEL: Level = Level::Debug;
#[cfg(not(debug_assertions))]
const OWN_LEVEL: Level = Level::Info;

/// Most verbose level kept for every other crate.
const OTHER_LEVEL: Level = Level::Warn;

/// Global ceiling given to the `log` crate.
#[cfg(debug_assertions)]
pub const MAX_LEVEL: LevelFilter = LevelFilter::Debug;
#[cfg(not(debug_assertions))]
pub const MAX_LEVEL: LevelFilter = LevelFilter::Info;

/// Whether a record from `target` at `level` is kept.
pub fn enabled(target: &str, level: Level) -> bool {
    let ceiling = if target.starts_with("anyvox") {
        OWN_LEVEL
    } else {
        OTHER_LEVEL
    };
    level <= ceiling
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_crates_log_warnings_only() {
        assert!(enabled("tungstenite::handshake", Level::Warn));
        assert!(!enabled("tungstenite::handshake", Level::Info));
        assert!(!enabled("tauri::ipc", Level::Debug));
        assert!(enabled("anyvox_desktop::bridge", Level::Info));
        assert!(!enabled("anyvox_gemini::session", Level::Trace));
    }
}
