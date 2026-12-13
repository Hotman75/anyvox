//! The inbound direction's endpoints and playback settings: it listens to
//! the chosen call application and plays the translation in the
//! headphones, at the translation volume, in the call mode only. Without a
//! call application (or in the "try my voice" mode) its streams stay
//! closed and nothing is reported missing.

use crate::engine::engine::Engine;
use crate::error::ErrorCode;
use crate::ports::devices::DeviceId;

impl Engine {
    /// Opens, keeps or closes the inbound streams: the call application
    /// and the `headphones`.
    pub(super) fn sync_inbound_streams(&mut self, headphones: Option<&DeviceId>) {
        let Some(source) = self.inbound_source() else {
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

    /// Applies the playback settings: speaker mode (the microphone closes
    /// while the inbound translation plays) and the translation volume.
    pub(super) fn apply_playback_settings(&mut self) {
        let settings = &self.snapshot.settings;
        self.outbound.set_speaker_mode(settings.speaker_mode);
        self.inbound.set_volume(settings.translation_volume);
    }
}
