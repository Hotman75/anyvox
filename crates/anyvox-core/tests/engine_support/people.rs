//! Helpers shared by the tests of a voice per person: a call where several
//! people speak in turn, and the sessions translating each of them.

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::separation::SeparationState;
use anyvox_core::audio::format::BLOCK_SAMPLES;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};
use anyvox_core::people::MAX_PEOPLE;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_session::FakeSessionControl;
use anyvox_testkit::fake_sink::Recording;

use super::{Echo, Harness};

/// The voices suggested: two for deep voices, two for high ones.
pub const VOICES: [&str; MAX_PEOPLE] = ["deep-1", "deep-2", "high-1", "high-2"];

pub fn voices() -> [VoiceChoice; MAX_PEOPLE] {
    VOICES.map(voice)
}

pub fn voice(name: &str) -> VoiceChoice {
    VoiceChoice::Prebuilt(VoiceName::new(name).expect("valid name"))
}

impl Harness {
    /// Two-way harness, the option on, translation still off.
    pub fn with_people() -> Self {
        Self::with_people_under(Policy::default(), Recording::All)
    }

    /// Like [`Harness::with_people`] with another policy, the sinks keeping
    /// only `recording`.
    pub fn with_people_under(policy: Policy, recording: Recording) -> Self {
        let mut h = Self::two_way_recording(policy, recording);
        h.command(EngineCommand::SetVoicePerPerson(true));
        h
    }

    /// State of the voices per person, as published.
    pub fn people_state(&self) -> SeparationState {
        self.snapshot().people.state
    }

    /// `person` says `signal` in the call.
    pub fn run_person(&mut self, echo: &mut Echo, person: usize, signal: &[f32]) {
        self.voice_prints.set_speaker(person);
        for block in signal.chunks(BLOCK_SAMPLES) {
            echo.serve(self);
            self.step_two_way(&[0.0; BLOCK_SAMPLES], block);
        }
    }

    /// Sessions opened with the voice `name`, in opening order.
    pub fn sessions_of(&self, name: &str) -> Vec<FakeSessionControl> {
        let wanted = voice(name);
        self.inbound_sessions()
            .into_iter()
            .filter(|session| session.config().voice == wanted)
            .collect()
    }

    /// Seconds of sound sent with the voice `name`.
    pub fn seconds_sent(&self, name: &str) -> f32 {
        let samples: usize = self
            .sessions_of(name)
            .iter()
            .map(|session| session.sent_samples().len())
            .sum();
        samples as f32 / 16_000.0
    }
}
