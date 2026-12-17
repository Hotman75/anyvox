//! Speech that the service answers with silence (already in the language
//! translated into) is told in the snapshot, until something is translated
//! or the languages change.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::config::direction::Direction;
use anyvox_core::config::languages::{LanguageCode, LanguagePair};
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::listen::{self, RATE, play};
use engine_support::{Echo, Harness};

/// The service answering at `amplitude` (zero: silence).
fn answering(amplitude: f32) -> Echo {
    Echo::new(Duration::from_millis(300), vec![amplitude])
}

fn speech(secs: u64) -> Vec<f32> {
    signals::speech_like(RATE, Duration::from_secs(secs), 11)
}

/// Whether an event said that listening goes `untranslated`, or no longer.
fn told(h: &Harness, untranslated: bool) -> bool {
    h.events.contains(&EngineEvent::UntranslatedChanged {
        direction: Direction::Inbound,
        untranslated,
    })
}

fn swapped() -> LanguagePair {
    LanguagePair {
        mine: LanguageCode::new("en").expect("valid code"),
        theirs: LanguageCode::new("fr").expect("valid code"),
    }
}

/// Listening to speech that has gone untranslated long enough.
fn untranslated() -> Harness {
    let mut h = Harness::listen(Policy::default());
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(&mut h, &mut answering(0.0), &speech(5));
    assert!(!h.snapshot().inbound.untranslated, "too early to tell");
    play(&mut h, &mut answering(0.0), &speech(15));
    assert!(h.snapshot().inbound.untranslated);
    assert!(!h.snapshot().outbound.untranslated, "the other way is off");
    assert!(told(&h, true), "windows are told");
    h
}

#[test]
fn speech_answered_with_silence_is_told_until_something_is_translated() {
    let mut h = untranslated();
    play(&mut h, &mut answering(0.4), &speech(2));
    assert!(!h.snapshot().inbound.untranslated);
    assert!(told(&h, false));
}

#[test]
fn translated_speech_is_never_told() {
    let mut h = Harness::listen(Policy::default());
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = listen::echo();
    for _ in 0..4 {
        play(&mut h, &mut echo, &speech(5));
        assert!(!h.snapshot().inbound.untranslated);
    }
}

#[test]
fn other_languages_or_a_stop_start_over() {
    let mut h = untranslated();
    h.command(EngineCommand::SetLanguages(swapped()));
    h.run(&signals::silence(RATE, Duration::from_millis(20)));
    assert!(!h.snapshot().inbound.untranslated);

    let mut h = untranslated();
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.run(&signals::silence(RATE, Duration::from_millis(20)));
    assert!(!h.snapshot().inbound.untranslated);
}

#[test]
fn silence_alone_is_not_told() {
    let mut h = Harness::listen(Policy::default());
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(
        &mut h,
        &mut answering(0.0),
        &signals::silence(RATE, Duration::from_secs(20)),
    );
    assert!(!h.snapshot().inbound.untranslated);
}
