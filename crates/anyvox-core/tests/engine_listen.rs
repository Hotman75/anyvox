//! J2-10: the "listen" mode translates an application for the user into
//! the headphones, lowers that application's own volume only while the
//! translation plays, compensates the capture for it, and always gives the
//! application its volume back.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::BLOCK_SAMPLES;
use anyvox_core::config::mode::Mode;
use anyvox_core::config::volume::Volume;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_levels::AppLevels;
use anyvox_core::ports::volume_restore::{SavedVolume, VolumeRestoreStore};
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::SessionState;
use anyvox_testkit::fake_app_volume::FakeAppVolume;
use anyvox_testkit::memory_volume_restore::MemoryVolumeRestore;
use anyvox_testkit::signals;
use engine_support::listen::{
    LOWERED_LEVEL, ORIGINAL_LEVEL, RATE, assert_restored, close, echo, listen_app, listened_once,
    lowered_now, play, player_volume, speech_then_silence,
};
use engine_support::{Harness, block_peaks};

#[test]
fn listen_translates_the_application_into_the_headphones_only() {
    let (mut h, mut echo) = listened_once();
    play(
        &mut h,
        &mut echo,
        &signals::silence(RATE, Duration::from_secs(2)),
    );

    assert_eq!(h.service.sessions().len(), 1, "one session, inbound only");
    let session = &h.service.sessions()[0];
    assert_eq!(session.config().target_language.as_str(), "fr");
    assert!(!session.sent_samples().is_empty());
    let heard = block_peaks(&h.heard());
    assert!(heard.iter().filter(|p| close(**p, 0.4)).count() > 50);
    assert!(
        h.cable()
            .is_none_or(|c| block_peaks(&c.written()).iter().all(|p| *p < 1e-3)),
        "nothing goes to the virtual microphone"
    );
}

#[test]
fn the_application_is_lowered_only_while_the_translation_plays() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    // Silence: nothing played, nothing lowered.
    play(
        &mut h,
        &mut echo,
        &signals::silence(RATE, Duration::from_secs(1)),
    );
    assert!(
        h.app_volume.writes().is_empty(),
        "lowered before any translation"
    );

    let mut lowest = ORIGINAL_LEVEL;
    let mut first_lowered = None;
    let speech = speech_then_silence(5);
    for (i, block) in speech.chunks(BLOCK_SAMPLES).enumerate() {
        play(&mut h, &mut echo, block);
        let level = h.player_level().expect("player volume");
        lowest = lowest.min(level);
        if level < ORIGINAL_LEVEL - 0.01 && first_lowered.is_none() {
            first_lowered = Some(i);
        }
    }
    let first_heard = block_peaks(&h.heard())
        .iter()
        .position(|p| *p > 0.1)
        .expect("translation heard");
    let first_lowered = first_lowered.expect("lowered at some point");
    assert!(close(lowest, LOWERED_LEVEL), "lowest {lowest}");
    // 100 blocks of silence before the speech; the heard samples began
    // with the headphones, a few blocks before.
    assert!(
        first_lowered + 100 + 5 >= first_heard,
        "lowered at {first_lowered}, heard at {first_heard}"
    );
    // Back to the own level once the translation stopped.
    assert!(close(h.player_level().unwrap_or(0.0), ORIGINAL_LEVEL));
}

#[test]
fn stopping_restores_the_volume() {
    let (mut h, _) = lowered_now();
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_restored(&h);
}

#[test]
fn changing_mode_restores_the_volume() {
    let (mut h, _) = lowered_now();
    h.command(EngineCommand::SetMode(Mode::Call));
    assert_restored(&h);
}

/// The application cannot change while it is translated: the change is
/// refused, the application stays lowered, and switching off restores it.
#[test]
fn choosing_no_application_is_refused_while_live() {
    let (mut h, _) = lowered_now();
    h.events.clear();
    h.command(EngineCommand::SelectListenApp(None));
    assert!(h.events.contains(&EngineEvent::Error {
        direction: None,
        code: ErrorCode::LockedWhileLive,
    }));
    assert_eq!(h.snapshot().settings.listen_app, Some(listen_app()));
    assert!(h.player_level().is_some_and(|l| l < ORIGINAL_LEVEL - 0.1));
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_restored(&h);
    h.command(EngineCommand::SelectListenApp(None));
    assert_eq!(h.snapshot().settings.listen_app, None, "free once stopped");
}

/// A closed application stays reported as missing while the session works
/// on silence, until it is back.
#[test]
fn a_closed_application_stays_missing_while_streaming() {
    let mut h = Harness::listen(Policy::default());
    assert!(!h.snapshot().inbound.app_missing);
    let apps = h.snapshot().devices.apps.clone();
    h.devices.set_apps(Vec::new());
    h.step(&[0.0; BLOCK_SAMPLES]);
    h.command(EngineCommand::SetTranslationEnabled(true));
    let silence = signals::silence(RATE, Duration::from_secs(2));
    play(&mut h, &mut echo(), &silence);
    let inbound = h.snapshot().inbound.clone();
    assert_eq!(inbound.state, SessionState::Streaming);
    assert!(inbound.app_missing, "still missing once streaming");

    h.devices.set_apps(apps);
    play(&mut h, &mut echo(), &silence);
    assert!(!h.snapshot().inbound.app_missing, "found again");

    h.events.clear();
    h.devices.set_apps_keeping_captures(Vec::new());
    play(&mut h, &mut echo(), &silence);
    assert!(h.snapshot().inbound.app_missing, "closed while translating");
    assert!(h.events.contains(&EngineEvent::DevicesChanged), "told");
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.command(EngineCommand::SelectListenApp(None));
    h.step(&[0.0; BLOCK_SAMPLES]);
    assert!(!h.snapshot().inbound.app_missing, "nothing to look for");
}

#[test]
fn quitting_restores_the_volume() {
    let (mut h, _) = lowered_now();
    h.command(EngineCommand::Shutdown);
    assert_restored(&h);
}

#[test]
fn a_crash_is_repaired_at_the_next_start() {
    // What a crash leaves: the application lowered, its level journaled.
    let volume = FakeAppVolume::new();
    volume.set_level(&listen_app(), LOWERED_LEVEL);
    let journal = MemoryVolumeRestore::new();
    journal
        .save(&[SavedVolume {
            app: listen_app(),
            levels: AppLevels::uniform(ORIGINAL_LEVEL),
        }])
        .expect("saved");

    let h = Harness::with_volumes(
        Policy::default(),
        engine_support::listen::listen_settings(),
        volume.clone(),
        journal.clone(),
    );
    assert_restored(&h);
}

#[test]
fn a_crash_on_a_closed_application_is_repaired_when_it_comes_back() {
    let volume = FakeAppVolume::new();
    let journal = MemoryVolumeRestore::new();
    journal
        .save(&[SavedVolume {
            app: listen_app(),
            levels: AppLevels::uniform(ORIGINAL_LEVEL),
        }])
        .expect("saved");
    let mut h = Harness::with_volumes(
        Policy::default(),
        engine_support::listen::listen_settings(),
        volume.clone(),
        journal.clone(),
    );
    assert_eq!(
        journal.entries().len(),
        1,
        "kept until the application is back"
    );

    // The application opens its audio again; devices are checked
    // periodically.
    volume.set_level(&listen_app(), LOWERED_LEVEL);
    for _ in 0..500 {
        h.step(&[0.0; BLOCK_SAMPLES]);
    }
    assert_restored(&h);
}

/// The capture is compensated for the lowering: the session receives the
/// application at its own level, as if it had not been lowered.
#[test]
fn the_capture_is_compensated_for_the_lowering() {
    let speech = speech_then_silence(21);

    // Reference: an application without a volume session is never lowered.
    let mut reference = Harness::listen_with(
        Policy::default(),
        FakeAppVolume::new(),
        MemoryVolumeRestore::new(),
    );
    let mut echo_ref = echo();
    reference.command(EngineCommand::SetTranslationEnabled(true));
    play(&mut reference, &mut echo_ref, &speech);

    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(&mut h, &mut echo, &speech);
    assert!(
        h.app_volume
            .writes()
            .iter()
            .any(|(_, l)| *l < ORIGINAL_LEVEL - 0.1),
        "lowered during the test"
    );

    let expected = reference.service.sessions()[0].sent_samples();
    let sent = h.service.sessions()[0].sent_samples();
    let n = expected.len().min(sent.len());
    assert!(n > RATE as usize, "{n} samples sent");
    let to_f32 = |s: &[i16]| {
        s.iter()
            .map(|v| f32::from(*v) / 32_768.0)
            .collect::<Vec<_>>()
    };
    let expected = block_peaks(&to_f32(&expected[..n]));
    let sent = block_peaks(&to_f32(&sent[..n]));
    let loud = expected.iter().filter(|p| **p > 0.05).count();
    let matching = expected
        .iter()
        .zip(&sent)
        .filter(|(e, _)| **e > 0.05)
        .filter(|(e, s)| (**s / **e - 1.0).abs() < 0.1)
        .count();
    assert!(
        matching * 100 >= loud * 95,
        "{matching} of {loud} loud blocks at the original level"
    );
}

#[test]
fn the_volume_of_the_original_has_a_floor() {
    let mut h = Harness::listen(Policy::default());
    h.command(EngineCommand::SetOriginalVolume(Volume::from_percent(1)));
    let saved = h.settings.saved().expect("saved").original_volume;
    assert_eq!(saved, Volume::from_percent(5));
}

#[test]
fn a_lower_original_volume_lowers_deeper() {
    let mut h = Harness::listen_with(
        Policy::default(),
        player_volume(),
        MemoryVolumeRestore::new(),
    );
    h.command(EngineCommand::SetOriginalVolume(Volume::from_percent(10)));
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut lowest = ORIGINAL_LEVEL;
    for block in speech_then_silence(9).chunks(BLOCK_SAMPLES) {
        play(&mut h, &mut echo, block);
        lowest = lowest.min(h.player_level().unwrap_or(ORIGINAL_LEVEL));
    }
    assert!(close(lowest, ORIGINAL_LEVEL * 0.1), "lowest {lowest}");
}
