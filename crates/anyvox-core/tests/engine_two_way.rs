//! J2-3: the call's audio, captured from the call application, is the
//! second direction. Both directions run through one engine, renew one at a
//! time and never hold more than three sessions between them.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::languages::{LanguageCode, LanguagePair};
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_sink::Recording;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness, block_peaks};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const SILENCE: [f32; BLOCK_SAMPLES] = [0.0; BLOCK_SAMPLES];

/// Whether someone talks at step `step`: 8 s of speech, 1.5 s of pause,
/// shifted by `offset_ms`.
fn talking(step: usize, offset_ms: usize) -> bool {
    (step * 10 + offset_ms) % 9_500 < 8_000
}

/// Conversation on both sides through the engine, sessions renewed every
/// minute (instead of 55) so that each direction renews several times in
/// four virtual minutes: one renewal at a time, never more than three
/// sessions. The same over two virtual hours at the real ages is checked
/// on the supervisors (`session_renewal.rs`), the engine stepping 10 ms
/// blocks being too slow for that in a test.
#[test]
fn two_directions_renewing_never_exceed_three_sessions() {
    let policy = Policy {
        renew_at_age: Duration::from_secs(60),
        assumed_lifetime: Duration::from_secs(90),
        switch_margin: Duration::from_secs(10),
        ..Policy::default()
    };
    let mut h = Harness::two_way_recording(policy, Recording::CountersOnly);
    let mut echo = Echo::new(Duration::from_millis(500), vec![0.3]);
    echo.answer_silence = false;
    // Errors of the setup (call application and headphones not there yet).
    h.events.clear();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(10), 7);
    let blocks: Vec<&[f32]> = speech.chunks(BLOCK_SAMPLES).collect();

    let mut max_open = 0;
    for step in 0..4 * 60 * 100 {
        let mic = if talking(step, 0) {
            blocks[step % blocks.len()]
        } else {
            &SILENCE
        };
        let call = if talking(step, 4_000) {
            blocks[(step + 333) % blocks.len()]
        } else {
            &SILENCE
        };
        echo.serve(&h);
        h.step_two_way(mic, call);
        max_open = max_open.max(h.service.open_now());
    }

    assert!(max_open <= 3, "{max_open} sessions open at once");
    let inbound = h.inbound_sessions().len();
    let outbound = h.outbound_sessions().len();
    assert!(inbound >= 4, "inbound renewed: {inbound} sessions");
    assert!(outbound >= 4, "outbound renewed: {outbound} sessions");
    let headphones = h.headphones().expect("headphones open");
    let cable = h.cable().expect("cable open");
    assert!(headphones.written_count() > 0, "the call was translated");
    assert!(cable.written_count() > 0, "the user was translated");
    let errors: Vec<_> = h
        .events
        .iter()
        .filter(|e| matches!(e, EngineEvent::Error { .. }))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

/// The call's translation goes to the headphones only; its original is not
/// played, and nothing reaches the cable while the user is silent.
#[test]
fn the_call_is_translated_into_the_headphones() {
    let mut h = Harness::two_way(Policy::default());
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.4]);
    echo.answer_silence = false;
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(4), 3);
    let after = signals::silence(RATE, Duration::from_secs(3));
    for block in signals::concat(&[&speech, &after]).chunks(BLOCK_SAMPLES) {
        echo.serve(&h);
        h.step_two_way(&SILENCE, block);
    }

    assert_eq!(h.inbound_sessions().len(), 1);
    assert!(h.outbound_sessions().is_empty(), "the user never spoke");
    assert!(!h.inbound_sessions()[0].sent_samples().is_empty());
    let heard = block_peaks(&h.heard());
    let translated = heard.iter().filter(|p| (**p - 0.4).abs() < 0.03).count();
    assert!(translated > 100, "{translated} translated blocks");
    assert!(
        heard.iter().all(|p| *p < 0.03 || (*p - 0.4).abs() < 0.03),
        "only the translation is heard, never the original"
    );
    assert!(block_peaks(&h.played()).iter().all(|p| *p < 1e-3));
}

/// Translating only the user's voice (or choosing no call application)
/// leaves the outbound direction alone and opens no inbound session.
#[test]
fn inbound_off_opens_no_call_session() {
    let mut h = Harness::two_way(Policy::default());
    h.command(EngineCommand::SetCallScope(CallScope::Mine));
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(3), 5);
    for block in speech.chunks(BLOCK_SAMPLES) {
        h.step_two_way(block, block);
    }
    assert!(h.inbound_sessions().is_empty());
    assert_eq!(h.outbound_sessions().len(), 1);
}

fn pair(mine: &str, theirs: &str) -> LanguagePair {
    LanguagePair {
        mine: LanguageCode::new(mine).expect("valid code"),
        theirs: LanguageCode::new(theirs).expect("valid code"),
    }
}

/// Longest run of blocks without translation (peak under 0.1) between the
/// first and the last translated block of `samples`.
fn longest_gap(samples: &[f32]) -> usize {
    let peaks = block_peaks(samples);
    let first = peaks.iter().position(|p| *p >= 0.1).expect("translated");
    let last = peaks.iter().rposition(|p| *p >= 0.1).expect("translated");
    peaks[first..=last]
        .split(|peak| *peak >= 0.1)
        .map(<[f32]>::len)
        .max()
        .unwrap_or(0)
}

/// Target languages of the sessions opened from `from` on.
fn targets(h: &Harness, from: usize) -> Vec<String> {
    h.service.sessions()[from..]
        .iter()
        .map(|s| s.config().target_language.as_str().to_owned())
        .collect()
}

/// The user's language changed while the call is being translated: the
/// call's translation moves to a session in the new language, with no gap
/// in the headphones over 1.6 s (the old session's final quiet,
/// `drain_successor_quiet`, 1.5 s: a gap is better than a cut, plus a
/// margin), and the outbound direction is untouched.
#[test]
fn changing_my_language_while_the_call_is_translated_has_no_gap() {
    let mut h = Harness::two_way(Policy::default());
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.3, 0.5]);
    // Silence is answered with silence, as the service does: the old
    // session, fed silence after the switch, falls quiet.
    echo.answer_silence = false;
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(8), 9);
    let after = signals::silence(RATE, Duration::from_secs(3));
    let call = signals::concat(&[&speech, &after]);
    for (step, block) in call.chunks(BLOCK_SAMPLES).enumerate() {
        if step == 300 {
            assert_eq!(h.service.opened(), 1, "the call's session only");
            h.command(EngineCommand::SetLanguages(pair("de", "en")));
        }
        echo.serve(&h);
        h.step_two_way(&SILENCE, block);
        assert!(h.service.open_now() <= 3);
    }

    assert_eq!(
        targets(&h, 0),
        ["fr", "de"],
        "one session in the new language"
    );
    let new = &h.service.sessions()[1];
    assert!(!new.sent_samples().is_empty(), "the call went on to it");
    let gap = longest_gap(&h.heard());
    // Measured: 1.19 s.
    assert!(gap <= 160, "{} ms without translation", gap * 10);
    let peaks = block_peaks(&h.heard());
    assert!(
        peaks.iter().any(|p| (*p - 0.5).abs() < 0.03),
        "the new language is heard"
    );
    assert!(block_peaks(&h.played()).iter().all(|p| *p < 1e-3));
    assert_eq!(echo.lost_sound, 0, "answers refused by a closed session");
}

/// Both languages swapped while both people talk: each direction moves to
/// a session in its new language, one renewal at a time, never more than
/// three sessions, and both translations go on without a gap over 1.6 s
/// (the old session's final quiet, `drain_successor_quiet`, 1.5 s: a gap
/// is better than a cut, plus a margin).
#[test]
fn swapping_the_two_languages_mid_call() {
    let mut h = Harness::two_way(Policy::default());
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.3, 0.3, 0.5, 0.5]);
    echo.answer_silence = false;
    h.events.clear();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mine = signals::speech_like(RATE, Duration::from_secs(10), 11);
    let theirs = signals::speech_like(RATE, Duration::from_secs(10), 13);
    let after = signals::silence(RATE, Duration::from_secs(3));
    let mic = signals::concat(&[&mine, &after]);
    let call = signals::concat(&[&theirs, &after]);
    let mut max_open = 0;
    for (step, (mic, call)) in mic
        .chunks(BLOCK_SAMPLES)
        .zip(call.chunks(BLOCK_SAMPLES))
        .enumerate()
    {
        if step == 300 {
            assert_eq!(h.service.opened(), 2, "one session per direction");
            h.command(EngineCommand::SetLanguages(pair("en", "fr")));
        }
        echo.serve(&h);
        h.step_two_way(mic, call);
        max_open = max_open.max(h.service.open_now());
    }

    assert!(max_open <= 3, "{max_open} sessions open at once");
    let mut swapped = targets(&h, 2);
    swapped.sort();
    assert_eq!(swapped, ["en", "fr"], "one new session per direction");
    for session in &h.service.sessions()[2..] {
        assert!(!session.sent_samples().is_empty(), "used after the swap");
    }
    for (side, output) in [("headphones", h.heard()), ("cable", h.played())] {
        let gap = longest_gap(&output);
        // Measured: 1.19 s on both sides.
        assert!(gap <= 160, "{side}: {} ms without translation", gap * 10);
        assert!(
            block_peaks(&output).iter().any(|p| (*p - 0.5).abs() < 0.03),
            "{side}: the new session is heard"
        );
    }
    let errors: Vec<_> = h
        .events
        .iter()
        .filter(|e| matches!(e, EngineEvent::Error { .. }))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(echo.lost_sound, 0, "answers refused by a closed session");
}
