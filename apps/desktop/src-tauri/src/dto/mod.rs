//! Serializable mirrors of the core's API types, sent to the interface.
//!
//! The core knows nothing of serialization: these types copy what a window
//! needs, in camelCase JSON. They never carry the API key (only whether one
//! is stored) and carry errors as codes, never as text. Durations are whole
//! milliseconds; costs are micro-dollars.

pub mod api_keys;
pub mod assembly;
pub mod bubble_style;
pub mod cable;
pub mod call_scope;
pub mod connection;
pub mod devices;
pub mod envelope;
pub mod event;
pub mod input;
pub mod language_catalog;
pub mod levels;
pub mod mode;
pub mod pricing;
pub mod received_as;
pub mod recording;
pub mod request;
pub mod settings;
pub mod snapshot;
pub mod speak;
pub mod start_mode;
pub mod state;
pub mod text_line;
pub mod typed_translation;
pub mod update;
pub mod usage;
pub mod voice_info;

use std::time::Duration;

/// `duration` in whole milliseconds, saturating.
pub(crate) fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn millis_truncates_and_saturates() {
        assert_eq!(millis(Duration::from_micros(1_999)), 1);
        assert_eq!(millis(Duration::MAX), u64::MAX);
    }
}
