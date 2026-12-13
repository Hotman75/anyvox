//! J2-10, after review: the "listen" mode never leaves an application
//! lowered nor its capture over-amplified, whatever happens meanwhile (the
//! journal cannot be saved, another application is chosen, the user moves
//! the volume, the engine thread panics, an application closed earlier
//! comes back while another one is listened to).

mod engine_support;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::BLOCK_SAMPLES;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::{AppAudioInfo, AppId};
use anyvox_core::ports::app_levels::AppLevels;
use anyvox_core::ports::volume_restore::{SavedVolume, VolumeRestoreStore};
use anyvox_core::session::policy::Policy;
use anyvox_testkit::memory_volume_restore::MemoryVolumeRestore;
use anyvox_testkit::signals;
use engine_support::listen::{
    ORIGINAL_LEVEL, RATE, assert_restored, echo, listen_app, lowered_now, play, player_volume,
};
use engine_support::{Harness, block_peaks};

fn errors(h: &Harness, wanted: ErrorCode) -> usize {
    h.events
        .iter()
        .filter(|e| matches!(e, EngineEvent::Error { code, .. } if *code == wanted))
        .count()
}

/// Peaks of the last `seconds` of audio sent to the service.
fn sent_tail(h: &Harness, seconds: f32) -> Vec<f32> {
    let sent = h.service.sessions().last().expect("session").sent_samples();
    // The service receives 16 kHz audio.
    let take = (seconds * 16_000.0) as usize;
    let tail = &sent[sent.len().saturating_sub(take)..];
    let samples: Vec<f32> = tail.iter().map(|v| f32::from(*v) / 32_768.0).collect();
    block_peaks(&samples)
}

#[test]
fn an_application_is_never_lowered_when_its_level_cannot_be_saved() {
    let journal = MemoryVolumeRestore::new();
    journal.set_failure(Some(ErrorCode::VolumeJournalUnavailable));
    let mut h = Harness::listen_with(Policy::default(), player_volume(), journal.clone());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(3), 4);
    for block in speech.chunks(BLOCK_SAMPLES) {
        play(&mut h, &mut echo, block);
        assert_eq!(h.player_level(), Some(ORIGINAL_LEVEL), "never lowered");
    }
    assert!(h.app_volume.writes().is_empty());
    assert!(journal.entries().is_empty());
    assert!(errors(&h, ErrorCode::VolumeJournalUnavailable) >= 1);
}

/// Another application chosen after the first was lowered (refused while
/// live, so after switching off and on again): the gain that undid the
/// first one's lowering does not amplify the second one.
#[test]
fn choosing_another_application_drops_the_compensation() {
    let (mut h, mut echo) = lowered_now();
    let other = AppId::new("other");
    h.devices.set_apps(vec![
        AppAudioInfo {
            id: listen_app(),
            display_name: "Player".to_owned(),
            is_browser: false,
        },
        AppAudioInfo {
            id: other.clone(),
            display_name: "Other".to_owned(),
            is_browser: false,
        },
    ]);
    h.step(&[0.0; BLOCK_SAMPLES]);
    h.command(EngineCommand::SelectListenApp(Some(other.clone())));
    assert_eq!(
        h.snapshot().settings.listen_app,
        Some(listen_app()),
        "locked"
    );
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.command(EngineCommand::SelectListenApp(Some(other.clone())));
    h.command(EngineCommand::SetTranslationEnabled(true));
    for _ in 0..10 {
        echo.serve(&h);
        h.step(&[0.0; BLOCK_SAMPLES]);
    }
    assert_eq!(h.player_level(), Some(ORIGINAL_LEVEL), "first one restored");

    // The other application has no volume control: it is never lowered,
    // its capture comes at its own level.
    let tone = signals::sine(RATE, 440.0, 0.2, Duration::from_secs(2));
    for block in tone.chunks(BLOCK_SAMPLES) {
        echo.serve(&h);
        if let Some(capture) = h.devices.app_capture(&other) {
            capture.push(block);
        }
        h.step(&[0.0; BLOCK_SAMPLES]);
    }
    let tail = sent_tail(&h, 1.0);
    assert!(!tail.is_empty());
    let loudest = tail.iter().copied().fold(0.0, f32::max);
    assert!(loudest > 0.1, "the other application is heard: {loudest}");
    assert!(loudest < 0.25, "not amplified: {loudest}");
}

/// The user moves the application's volume while it is lowered: their
/// level stays, the capture is no longer amplified, the journal empties.
#[test]
fn a_volume_moved_by_the_user_is_kept_and_not_amplified() {
    let (mut h, mut echo) = lowered_now();
    let user_level = 0.5;
    h.app_volume.set_level(&listen_app(), user_level);
    let speech = signals::speech_like(RATE, Duration::from_secs(2), 8);
    play(&mut h, &mut echo, &speech);

    let speech_peak = block_peaks(&speech).into_iter().fold(0.0, f32::max);
    let tail = sent_tail(&h, 1.0);
    let loudest = tail.iter().copied().fold(0.0, f32::max);
    assert!(
        loudest <= speech_peak * user_level / ORIGINAL_LEVEL + 0.05,
        "sent {loudest}, the application plays {}",
        speech_peak * user_level / ORIGINAL_LEVEL
    );
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert!(
        h.player_level()
            .is_some_and(|l| (l - user_level).abs() < 0.02),
        "the user's level stays: {:?}",
        h.player_level()
    );
    assert!(h.volume_restore.entries().is_empty());
}

#[test]
fn an_engine_thread_that_panics_sets_the_volume_back() {
    let (h, _) = lowered_now();
    let volume = h.app_volume.clone();
    let journal = h.volume_restore.clone();
    let engine = h.engine;
    let outcome = catch_unwind(AssertUnwindSafe(move || {
        let _engine = engine;
        panic!("the engine thread fails");
    }));
    assert!(outcome.is_err());
    assert_eq!(volume.level(&listen_app()), Some(ORIGINAL_LEVEL));
    assert!(journal.entries().is_empty());
}

/// An application lowered then closed is set back when it plays again,
/// even while another one is being listened to.
#[test]
fn a_closed_application_is_restored_while_another_is_listened_to() {
    let closed = AppId::new("closed");
    let journal = MemoryVolumeRestore::new();
    journal
        .save(&[SavedVolume {
            app: closed.clone(),
            levels: AppLevels::uniform(0.9),
        }])
        .expect("saved");
    let mut h = Harness::listen_with(Policy::default(), player_volume(), journal.clone());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(
        &mut h,
        &mut echo,
        &signals::speech_like(RATE, Duration::from_secs(1), 2),
    );

    h.app_volume.set_level(&closed, 0.2);
    play(
        &mut h,
        &mut echo,
        &signals::speech_like(RATE, Duration::from_secs(5), 3),
    );
    assert_eq!(h.app_volume.level(&closed), Some(0.9));
    assert!(journal.entries().iter().all(|e| e.app != closed));
}

/// The volume side answers one step late (as the system adapter does) and
/// fails for a while in the middle of the ramp: the failed steps are never
/// taken for a change by the user, the lowering goes on, and stopping sets
/// the application back to its own level.
#[test]
fn a_failure_in_the_middle_of_the_ramp_still_ends_at_the_own_level() {
    let mut h = Harness::listen(Policy::default());
    h.app_volume.set_deferred(true);
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(3), 11);
    let mut blocks = speech.chunks(BLOCK_SAMPLES);
    // Up to the first ramp step applied.
    for block in blocks.by_ref() {
        play(&mut h, &mut echo, block);
        if !h.app_volume.writes().is_empty() {
            break;
        }
    }
    assert!(!h.app_volume.writes().is_empty(), "the ramp started");
    h.app_volume
        .set_failure(Some(ErrorCode::AppVolumeUnavailable));
    for block in blocks.by_ref().take(15) {
        play(&mut h, &mut echo, block);
    }
    h.app_volume.set_failure(None);
    for block in blocks {
        play(&mut h, &mut echo, block);
    }
    assert!(
        h.player_level().is_some_and(|l| l < ORIGINAL_LEVEL - 0.1),
        "still lowered, not given up: {:?}",
        h.player_level()
    );
    assert_eq!(h.volume_restore.entries().len(), 1, "own level kept");

    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_restored(&h);
}
