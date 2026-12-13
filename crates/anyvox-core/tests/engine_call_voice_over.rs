//! J3, lot 1b: in a call, the other side's original voice is lowered while
//! their translation plays (voice-over, hypothesis H38 behind the
//! `CALL_VOICE_OVER` switch), with the same journal and restore as in
//! "listen" mode; translating only the user's voice never lowers it.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::volume::Volume;
use anyvox_core::engine::assembly::CALL_VOICE_OVER;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::two_way::CALL_APP;
use engine_support::{Echo, Harness};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const SILENCE: [f32; BLOCK_SAMPLES] = [0.0; BLOCK_SAMPLES];
const OWN_LEVEL: f32 = 0.8;

fn call_app() -> AppId {
    AppId::new(CALL_APP)
}

/// Call harness, the call application's own volume at [`OWN_LEVEL`].
fn call_harness() -> (Harness, Echo) {
    let h = Harness::two_way(Policy::default());
    h.app_volume.set_level(&call_app(), OWN_LEVEL);
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.4]);
    echo.answer_silence = false;
    (h, echo)
}

fn call_level(h: &Harness) -> Option<f32> {
    h.app_volume.level(&call_app())
}

/// The other side speaks for three seconds, the user stays quiet; returns
/// the lowest own level of the call application meanwhile.
fn other_side_speaks(h: &mut Harness, echo: &mut Echo, seed: u64) -> f32 {
    let speech = signals::speech_like(RATE, Duration::from_secs(3), seed);
    let mut lowest = OWN_LEVEL;
    for block in speech.chunks(BLOCK_SAMPLES) {
        let level = call_level(h).unwrap_or(OWN_LEVEL);
        let through: Vec<f32> = block.iter().map(|s| s * level / OWN_LEVEL).collect();
        echo.serve(h);
        h.step_two_way(&SILENCE, &through);
        lowest = lowest.min(call_level(h).unwrap_or(OWN_LEVEL));
    }
    lowest
}

fn assert_restored(h: &Harness) {
    assert_eq!(call_level(h), Some(OWN_LEVEL), "own volume back");
    assert!(h.volume_restore.entries().is_empty(), "journal emptied");
}

#[test]
fn the_call_is_lowered_while_its_translation_plays() {
    const { assert!(CALL_VOICE_OVER, "switch on for this lot") };
    let (mut h, mut echo) = call_harness();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let lowest = other_side_speaks(&mut h, &mut echo, 11);
    assert!(lowest < OWN_LEVEL - 0.1, "lowered: {lowest}");
    assert_eq!(h.volume_restore.entries().len(), 1, "journal written");

    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_restored(&h);
}

#[test]
fn the_original_volume_setting_sets_the_depth() {
    let (mut h, mut echo) = call_harness();
    h.command(EngineCommand::SetOriginalVolume(Volume::from_percent(50)));
    h.command(EngineCommand::SetTranslationEnabled(true));
    let lowest = other_side_speaks(&mut h, &mut echo, 11);
    assert!(
        (lowest - OWN_LEVEL * 0.5).abs() < 0.05,
        "lowered to half: {lowest}"
    );
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_restored(&h);
}

#[test]
fn translating_only_my_voice_never_lowers_the_call() {
    let (mut h, mut echo) = call_harness();
    h.command(EngineCommand::SetCallScope(CallScope::Mine));
    h.command(EngineCommand::SetTranslationEnabled(true));
    let lowest = other_side_speaks(&mut h, &mut echo, 11);
    assert_eq!(lowest, OWN_LEVEL, "never lowered");
    assert!(h.app_volume.writes().is_empty());
    assert!(h.volume_restore.entries().is_empty());
}

#[test]
fn switching_to_mine_restores_the_call() {
    let (mut h, mut echo) = call_harness();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let lowest = other_side_speaks(&mut h, &mut echo, 11);
    assert!(lowest < OWN_LEVEL - 0.1, "lowered: {lowest}");

    h.command(EngineCommand::SetCallScope(CallScope::Mine));
    for _ in 0..50 {
        echo.serve(&h);
        h.step_two_way(&SILENCE, &SILENCE);
    }
    assert_restored(&h);
}

#[test]
fn leaving_the_call_mode_restores_the_call() {
    let (mut h, mut echo) = call_harness();
    h.command(EngineCommand::SetTranslationEnabled(true));
    other_side_speaks(&mut h, &mut echo, 11);
    h.command(EngineCommand::SetMode(
        anyvox_core::config::mode::Mode::Listen,
    ));
    assert_restored(&h);
}
