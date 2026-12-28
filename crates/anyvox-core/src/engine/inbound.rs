//! The inbound direction's endpoints and playback settings: it carries the
//! listening chain, listening to its application (the call, or the
//! listened one) and playing the translation in the headphones, at the
//! translation volume. Without a listening chain or an application its
//! streams stay closed and nothing is reported missing.

use crate::engine::engine::Engine;
use crate::engine::source_target::SourceTarget;
use crate::error::ErrorCode;
use crate::ports::devices::DeviceId;

impl Engine {
    /// Opens, keeps or closes the inbound streams: the listening chain's
    /// application and the `headphones`.
    pub(super) fn sync_inbound_streams(&mut self, headphones: Option<&DeviceId>) {
        let source = self.inbound_source();
        self.inbound
            .state
            .set_app_missing(self.is_app_missing(source.as_ref()));
        let Some(source) = source else {
            self.inbound.close_streams();
            return;
        };
        self.inbound.sync_streams_to(
            self.deps.devices.as_ref(),
            Some(self.deps.apps.as_ref()),
            Some(&source),
            headphones,
            ErrorCode::DeviceNotFound,
            &mut self.events,
        );
    }

    /// Whether `source` is an application absent from the list. An open
    /// capture says nothing of it: it waits for its application to return.
    fn is_app_missing(&self, source: Option<&SourceTarget>) -> bool {
        let devices = &self.snapshot.devices;
        match source {
            Some(SourceTarget::App(app)) => {
                devices.app_capture_supported && devices.apps.iter().all(|a| &a.id != app)
            }
            _ => false,
        }
    }

    /// Applies the playback settings: speaker mode (the microphone closes
    /// while the inbound translation plays), the translation volume, and
    /// the voice left out for text alone, as long as the text can be read.
    /// A band released from the front does not count: another window may
    /// cover it, and the translation would be lost.
    pub(super) fn apply_playback_settings(&mut self) {
        self.apply_mic_closing();
        self.inbound
            .set_volume(self.snapshot.settings.translation_volume);
        let settings = &self.snapshot.settings;
        let read = (settings.text_panel_open && self.text_visible)
            || (settings.subtitles.shown && settings.subtitles.pinned && self.subtitles_visible);
        self.inbound
            .set_voice_silenced(read && !settings.received_as.is_spoken());
    }
}
