//! Delivers the bridge's output to the webviews as Tauri events.

use std::fmt;
use std::sync::Arc;

use tauri::{AppHandle, Emitter};

use crate::bridge::levels::LevelSubscriptions;
use crate::bridge::{ENVELOPE_CHANNEL, EVENT_CHANNEL, LEVELS_CHANNEL, TEXT_CHANNEL, UiSink};
use crate::dto::envelope::DirectionEnvelopeDto;
use crate::dto::event::EventDto;
use crate::dto::levels::LevelsDto;
use crate::dto::text_line::TextLineDto;
use crate::subtitles_window::{self, SUBTITLES};
use crate::window::MAIN;
use crate::{outside_toggle, spending_notice, tray_menu, typed_window};

/// [`UiSink`] emitting engine events to every webview of the application,
/// and level frames and sound trace batches to the subscribed windows only. Without a window,
/// emitting does nothing. A spending threshold reached also shows a Windows
/// notification, the tray menu follows the translation switch and the
/// interface language, the subtitles and the typed translation follow their settings, and a start asked outside the windows then refused
/// shows the main window.
pub struct TauriSink {
    app: AppHandle,
    levels: Arc<LevelSubscriptions>,
}

impl TauriSink {
    /// Sink for `app`; level frames go to the windows in `levels`.
    pub fn new(app: AppHandle, levels: Arc<LevelSubscriptions>) -> Self {
        Self { app, levels }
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
        if let EventDto::SpendingAlert { period } = event {
            spending_notice::show(&self.app, *period);
        }
        if let EventDto::TranslationEnabledChanged(_)
        | EventDto::TranslationPausedChanged(_)
        | EventDto::SettingsChanged(_) = event
        {
            tray_menu::refresh(&self.app);
        }
        if let EventDto::SettingsChanged(_) = event {
            subtitles_window::sync(&self.app);
            typed_window::sync(&self.app);
        }
        outside_toggle::observe(&self.app, event);
    }

    fn levels(&self, levels: &LevelsDto) {
        for window in self.levels.windows() {
            let _ = self.app.emit_to(window.as_str(), LEVELS_CHANNEL, levels);
        }
    }

    fn envelope(&self, envelope: &DirectionEnvelopeDto) {
        for window in self.levels.windows() {
            let _ = self
                .app
                .emit_to(window.as_str(), ENVELOPE_CHANNEL, envelope);
        }
    }

    /// To the only windows that show text.
    fn text(&self, line: &TextLineDto) {
        for window in [MAIN, SUBTITLES] {
            if self.app.emit_to(window, TEXT_CHANNEL, line).is_err() {
                log::debug!("text not delivered");
            }
        }
    }
}
