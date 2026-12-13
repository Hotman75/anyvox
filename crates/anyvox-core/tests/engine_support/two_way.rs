//! Helpers shared by the two-way engine tests: a call application whose
//! audio the inbound direction captures, and headphones it plays to.

use anyvox_core::audio::format::BLOCK_SAMPLES;
use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::settings::Settings;
use anyvox_core::ports::app_audio::{AppAudioInfo, AppId};
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_session::FakeSessionControl;
use anyvox_testkit::fake_sink::Recording;
use anyvox_testkit::fake_source::FakeSourceHandle;

use super::{Harness, settings_with_languages};

/// Identifier of the fake call application.
pub const CALL_APP: &str = "call-app";

/// Languages chosen, the call application selected, both directions on.
pub fn two_way_settings() -> Settings {
    Settings {
        call_app: Some(AppId::new(CALL_APP)),
        call_scope: CallScope::Both,
        ..settings_with_languages()
    }
}

/// Whether `session` translates the call for the user (into "fr", the
/// user's language in [`settings_with_languages`]).
pub fn is_inbound(session: &FakeSessionControl) -> bool {
    session.config().target_language.as_str() == "fr"
}

impl Harness {
    /// Two-way harness: microphone, cable, headphones and the call
    /// application present, `policy` for both directions.
    pub fn two_way(policy: Policy) -> Self {
        Self::two_way_recording(policy, Recording::All)
    }

    /// Like [`Harness::two_way`], the sinks keeping only `recording`.
    pub fn two_way_recording(policy: Policy, recording: Recording) -> Self {
        let mut h = Self::with_recording(policy, two_way_settings(), recording);
        h.devices.set_apps(vec![AppAudioInfo {
            id: AppId::new(CALL_APP),
            display_name: "Call".to_owned(),
            is_browser: false,
        }]);
        h.add_headphones();
        h.step(&[0.0; BLOCK_SAMPLES]);
        h
    }

    /// Latest capture of the call application.
    pub fn call(&self) -> Option<FakeSourceHandle> {
        self.devices.app_capture(&AppId::new(CALL_APP))
    }

    /// Runs one step with `mic` on the microphone and `call` from the call
    /// application.
    pub fn step_two_way(&mut self, mic: &[f32], call: &[f32]) {
        if let Some(capture) = self.call() {
            capture.push(call);
        }
        self.step(mic);
    }

    /// Sessions translating the call, in opening order.
    pub fn inbound_sessions(&self) -> Vec<FakeSessionControl> {
        self.service
            .sessions()
            .into_iter()
            .filter(is_inbound)
            .collect()
    }

    /// Sessions translating the user, in opening order.
    pub fn outbound_sessions(&self) -> Vec<FakeSessionControl> {
        self.service
            .sessions()
            .into_iter()
            .filter(|s| !is_inbound(s))
            .collect()
    }
}
