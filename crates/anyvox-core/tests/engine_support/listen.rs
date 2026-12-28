//! Helpers shared by the "listen" engine tests: an application whose audio
//! is translated for the user, its own volume, and headphones.

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::mode::Mode;
use anyvox_core::config::settings::Settings;
use anyvox_core::ports::app_audio::{AppAudioInfo, AppId};
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_app_volume::FakeAppVolume;
use anyvox_testkit::fake_source::FakeSourceHandle;
use anyvox_testkit::memory_volume_restore::MemoryVolumeRestore;
use anyvox_testkit::signals;

use super::{Echo, Harness, settings_with_languages};

/// Sample rate of the signals played.
pub const RATE: u32 = INTERNAL_SAMPLE_RATE;

/// Identifier of the fake application listened to.
pub const LISTEN_APP: &str = "player";

/// Own volume of the application before anything lowers it.
pub const ORIGINAL_LEVEL: f32 = 0.8;

/// Own level while lowered: the original level at the default 25 %.
pub const LOWERED_LEVEL: f32 = ORIGINAL_LEVEL * 0.25;

/// Whether two levels are within 0.02.
pub fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.02
}

/// Translation answering 300 ms after each chunk at 0.4.
pub fn echo() -> Echo {
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.4]);
    echo.answer_silence = false;
    echo
}

/// Plays `signal` from the listened application, as its own volume lets
/// it through (the process loopback capture is assumed to follow the
/// session volume), the translation answering.
pub fn play(h: &mut Harness, echo: &mut Echo, signal: &[f32]) {
    for block in signal.chunks(BLOCK_SAMPLES) {
        let level = h.player_level().unwrap_or(ORIGINAL_LEVEL);
        let through: Vec<f32> = block.iter().map(|s| s * level / ORIGINAL_LEVEL).collect();
        echo.serve(h);
        h.step_listen(&through);
    }
}

/// Three seconds of speech then three of silence.
pub fn speech_then_silence(seed: u64) -> Vec<f32> {
    let speech = signals::speech_like(RATE, Duration::from_secs(3), seed);
    let after = signals::silence(RATE, Duration::from_secs(3));
    signals::concat(&[&speech, &after])
}

/// Harness listening, translation on, after the application spoke and the
/// translation played (the application lowered at some point).
pub fn listened_once() -> (Harness, Echo) {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(3), 11);
    play(&mut h, &mut echo, &speech);
    (h, echo)
}

/// Mid-translation: the application is lowered at this point.
pub fn lowered_now() -> (Harness, Echo) {
    let (h, echo) = listened_once();
    assert!(
        h.player_level().is_some_and(|l| l < ORIGINAL_LEVEL - 0.1),
        "lowered while the translation plays: {:?}",
        h.player_level()
    );
    assert_eq!(h.volume_restore.entries().len(), 1, "journal written");
    (h, echo)
}

/// The listened application is back at its own level, the journal empty.
pub fn assert_restored(h: &Harness) {
    assert_eq!(h.player_level(), Some(ORIGINAL_LEVEL), "own volume back");
    assert!(h.volume_restore.entries().is_empty(), "journal emptied");
}

/// The listened application as an identifier.
pub fn listen_app() -> AppId {
    AppId::new(LISTEN_APP)
}

/// Languages chosen and the application to listen to selected.
pub fn listen_settings() -> Settings {
    Settings {
        listen_app: Some(listen_app()),
        ..settings_with_languages()
    }
}

/// Application volumes with the listened application at [`ORIGINAL_LEVEL`].
pub fn player_volume() -> FakeAppVolume {
    let volume = FakeAppVolume::new();
    volume.set_level(&listen_app(), ORIGINAL_LEVEL);
    volume
}

impl Harness {
    /// "Listen" harness: the application, its volume and headphones
    /// present, the engine in [`Mode::Listen`], translation still off.
    pub fn listen(policy: Policy) -> Self {
        Self::listen_with(policy, player_volume(), MemoryVolumeRestore::new())
    }

    /// Like [`Harness::listen`] on volumes and a journal prepared by the
    /// test.
    pub fn listen_with(
        policy: Policy,
        app_volume: FakeAppVolume,
        volume_restore: MemoryVolumeRestore,
    ) -> Self {
        let mut h = Self::with_volumes(policy, listen_settings(), app_volume, volume_restore);
        h.add_listened_app();
        h
    }

    /// Adds the application and headphones, then enters [`Mode::Listen`].
    pub fn add_listened_app(&mut self) {
        self.devices.set_apps(vec![AppAudioInfo {
            id: listen_app(),
            display_name: "Player".to_owned(),
            is_browser: false,
        }]);
        self.add_headphones();
        self.step(&[0.0; BLOCK_SAMPLES]);
        self.command(EngineCommand::SetMode(Mode::Listen));
    }

    /// Latest capture of the listened application.
    pub fn listened(&self) -> Option<FakeSourceHandle> {
        self.devices.app_capture(&listen_app())
    }

    /// Runs one step with `block` from the listened application and
    /// silence on the microphone.
    pub fn step_listen(&mut self, block: &[f32]) {
        if let Some(capture) = self.listened() {
            capture.push(block);
        }
        self.step(&[0.0; BLOCK_SAMPLES]);
    }

    /// Own volume of the listened application now.
    pub fn player_level(&self) -> Option<f32> {
        self.app_volume.level(&listen_app())
    }
}
