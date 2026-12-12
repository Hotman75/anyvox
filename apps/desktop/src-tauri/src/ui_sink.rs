//! Delivers the bridge's output to the webviews as Tauri events.

use std::fmt;

use tauri::{AppHandle, Emitter};

use crate::bridge::{EVENT_CHANNEL, LEVELS_CHANNEL, UiSink};
use crate::dto::event::EventDto;
use crate::dto::levels::LevelsDto;

/// [`UiSink`] emitting to every webview of the application. Without a
/// window, emitting does nothing.
pub struct TauriSink {
    app: AppHandle,
}

impl TauriSink {
    /// Sink for `app`.
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl fmt::Debug for TauriSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TauriSink").finish_non_exhaustive()
    }
}

impl UiSink for TauriSink {
    fn event(&self, event: &EventDto) {
        if self.app.emit(EVENT_CHANNEL, event).is_err() {
            log::debug!("event not delivered");
        }
    }

    fn levels(&self, levels: &LevelsDto) {
        let _ = self.app.emit(LEVELS_CHANNEL, levels);
    }
}
