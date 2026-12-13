//! The inbound direction's endpoints and playback settings: it carries the
//! listening chain, listening to its application (the call, or the
//! listened one) and playing the translation in the headphones, at the
//! translation volume. Without a listening chain or an application its
//! streams stay closed and nothing is reported missing.

use crate::engine::engine::Engine;
use crate::error::ErrorCode;
use crate::ports::devices::DeviceId;

impl Engine {
    /// Opens, keeps or closes the inbound streams: the listening chain's
    /// application and the `headphones`.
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
        self.apply_mic_closing();
        self.inbound
            .set_volume(self.snapshot.settings.translation_volume);
    }
}
