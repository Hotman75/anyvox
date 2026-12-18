//! J1-15: complete outbound flow through the engine, on fake time.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::snapshot::OutputRoute;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::direction::Direction;
use anyvox_core::config::settings::Settings;
use anyvox_core::metrics::usage::TokenUsage;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::SessionState;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness, block_peaks, settings_with_languages};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

/// Translation off: the original voice reaches the cable. Translation on:
/// speech opens a session, is sent, and the translation (not the original)
/// reaches the cable; usage and latency are reported.
#[test]
fn speech_is_translated_onto_the_cable() {
    let mut h = Harness::new();
    assert_eq!(h.snapshot().outbound.state, SessionState::Off);
    assert!(h.snapshot().api_key_present);

    let original = signals::sine(RATE, 300.0, 0.3, secs(0.5));
    h.run(&original);
    let peaks = block_peaks(&h.played());
    assert!(
        peaks[10..].iter().all(|p| *p > 0.25),
        "original passes through while off"
    );
    assert_eq!(h.service.opened(), 0, "nothing opened while off");

    h.command(EngineCommand::SetTranslationEnabled(true));
    assert!(h.snapshot().translation_enabled);
    assert!(
        h.events
            .contains(&EngineEvent::TranslationEnabledChanged(true))
    );

    let mut echo = Echo::new(Duration::from_millis(400), vec![0.5]);
    let quiet = signals::silence(RATE, secs(2.0));
    let speech = signals::speech_like(RATE, secs(2.0), 3);
    let after = signals::silence(RATE, secs(4.0));
    let signal = signals::concat(&[&quiet, &speech, &after]);
    let before = h.played().len();
    h.run_with(&signal, |h| echo.serve(h));

    assert_eq!(h.service.opened(), 1);
    let session = h.service.last().expect("opened");
    assert!(session.sent_chunks().len() >= 20, "speech was sent");
    assert!(
        h.events.contains(&EngineEvent::StateChanged {
            direction: Direction::Outbound,
            state: SessionState::Streaming,
        }),
        "{:?}",
        h.events
    );

    // The translation tone (0.5) is on the cable, the speech (≤ 0.25 most
    // of the time, never 0.5 held over many blocks) is not mixed in.
    let peaks = block_peaks(&h.played()[before..]);
    let translated = peaks.iter().filter(|p| (**p - 0.5).abs() < 0.03).count();
    assert!(translated >= 150, "{translated} blocks of translation");

    let snapshot = h.snapshot().clone();
    assert!(snapshot.outbound.last_latency.is_some());
    assert!(h.events.iter().any(|e| matches!(
        e,
        EngineEvent::LatencyMeasured {
            direction: Direction::Outbound,
            ..
        }
    )));
    assert!(snapshot.usage.session.sent_audio >= secs(2.0));
    assert_eq!(snapshot.outbound.dropped_translation, 0);
    assert_eq!(
        h.cable().expect("open").gaps(),
        Vec::new(),
        "cable never ran dry"
    );
}

/// Usage reported by the session and audio lost by the adapter's receive
/// queue show in the snapshot.
#[test]
fn usage_and_lost_translation_are_visible() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, secs(1.0), 5);
    h.run(&speech);
    let session = h.service.last().expect("opened on speech");
    session.emit(SessionEvent::Usage(TokenUsage {
        input_tokens: 25,
        output_tokens: 40,
    }));
    session.set_dropped_audio(3);
    h.run(&signals::silence(RATE, secs(1.5)));

    let snapshot = h.snapshot();
    assert_eq!(snapshot.usage.session.tokens.output_tokens, 40);
    assert_eq!(snapshot.outbound.dropped_translation, 3);
    assert!(
        h.events
            .iter()
            .any(|e| matches!(e, EngineEvent::UsageChanged(_)))
    );
}

/// Both directions translated, languages not chosen yet.
fn without_languages() -> Settings {
    Settings {
        call_scope: CallScope::Both,
        ..Settings::default()
    }
}

/// Without languages there is no session: translation on still passes the
/// original voice through; choosing languages starts translating.
#[test]
fn no_session_until_languages_are_chosen() {
    let mut h = Harness::with_settings(Policy::default(), without_languages());
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::speech_like(RATE, secs(1.0), 9));
    assert_eq!(h.service.opened(), 0);
    assert_eq!(h.snapshot().outbound.state, SessionState::Off);
    assert_eq!(h.snapshot().outbound.output, OutputRoute::Original);
    // Silent again (longer than the speech release): choosing languages
    // mid-speech would connect at once.
    h.run(&signals::silence(RATE, secs(1.0)));

    h.command(EngineCommand::SetLanguages(
        settings_with_languages().languages.expect("set"),
    ));
    assert_eq!(h.settings.saves(), 1);
    assert_eq!(h.snapshot().outbound.state, SessionState::Dormant);
    assert_ne!(h.snapshot().outbound.output, OutputRoute::Original);
    h.run(&signals::speech_like(RATE, secs(1.0), 9));
    assert_eq!(h.service.opened(), 1);
}

/// Leading quiet, in milliseconds, of PCM16 audio sent at 16 kHz: time
/// before the first sample louder than about −34 dBFS.
fn leading_quiet_ms(samples: &[i16]) -> u64 {
    let onset = samples
        .iter()
        .position(|s| s.unsigned_abs() > 650)
        .expect("speech was sent");
    onset as u64 * 1_000 / 16_000
}

/// The 800 ms pre-roll reaches the session ahead of every utterance: the
/// first one (session opened by the speech) and the next one on the same
/// session, gone idle in between.
#[test]
fn pre_roll_is_sent_before_each_utterance() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let quiet = signals::silence(RATE, secs(1.0));
    let first = signals::speech_like(RATE, secs(1.5), 21);
    // Longer than the speech release and the tail of an unanswered
    // phrase (`first_audio_wait`).
    let pause = signals::silence(RATE, secs(6.0));
    let second = signals::speech_like(RATE, secs(1.5), 22);
    h.run(&signals::concat(&[&quiet, &first, &pause, &second, &pause]));

    assert_eq!(h.service.opened(), 1, "one session for both utterances");
    let session = h.service.last().expect("opened");
    let ends = session.audio_stream_ends();
    assert_eq!(ends.len(), 2, "one stream end per utterance");
    let log = session.sent_log();
    let utterance = |from: Option<_>, to| -> Vec<i16> {
        log.iter()
            .filter(|c| from.is_none_or(|f| c.at > f) && c.at <= to)
            .flat_map(|c| c.samples.iter().copied())
            .collect()
    };
    for (index, samples) in [utterance(None, ends[0]), utterance(Some(ends[0]), ends[1])]
        .iter()
        .enumerate()
    {
        let lead = leading_quiet_ms(samples);
        assert!(
            (700..=820).contains(&lead),
            "utterance {index}: {lead} ms sent before the speech"
        );
    }
}

/// Talks a steady voice for 300 ms, applies `command` mid-speech, keeps
/// talking 200 ms, then is answered: the session opens at once and the
/// latency of that answer is measured.
fn command_while_speaking(mut h: Harness, command: EngineCommand) {
    h.run(&signals::silence(RATE, secs(0.5)));
    h.run(&signals::sine(RATE, 220.0, 0.3, secs(0.3)));
    h.command(command);
    h.run(&signals::sine(RATE, 220.0, 0.3, secs(0.2)));
    assert_eq!(h.service.opened(), 1, "session opened while speaking");

    let mut echo = Echo::new(Duration::from_millis(400), vec![0.5]);
    h.run_with(&signals::silence(RATE, secs(2.0)), |h| echo.serve(h));
    assert!(
        h.events.iter().any(|e| matches!(
            e,
            EngineEvent::LatencyMeasured {
                direction: Direction::Outbound,
                ..
            }
        )),
        "latency measured"
    );
}

/// Languages chosen while the user is already speaking.
#[test]
fn languages_chosen_mid_speech_open_a_session() {
    let mut h = Harness::with_settings(Policy::default(), without_languages());
    h.command(EngineCommand::SetTranslationEnabled(true));
    command_while_speaking(
        h,
        EngineCommand::SetLanguages(settings_with_languages().languages.expect("set")),
    );
}

/// Translation switched on while the user is already speaking.
#[test]
fn translation_switched_on_mid_speech_is_measured() {
    command_while_speaking(Harness::new(), EngineCommand::SetTranslationEnabled(true));
}
