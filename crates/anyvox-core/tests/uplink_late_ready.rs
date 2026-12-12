//! A session that becomes ready after the speaker has stopped still gets the
//! held phrase, before the end of the audio stream.

use std::sync::Arc;
use std::time::Duration;

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::convert::i16_to_f32;
use anyvox_core::audio::format::{
    BLOCK_DURATION, BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE, UPLINK_SAMPLE_RATE,
};
use anyvox_core::config::languages::LanguageCode;
use anyvox_core::config::voices::VoiceChoice;
use anyvox_core::pipeline::uplink::{Uplink, UplinkConfig, UplinkRoute};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::translation::{SessionConfig, SessionEvent, TranslationConnector};
use anyvox_core::session::action::SendRoute;
use anyvox_core::session::gate::RenewalGate;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::SessionState;
use anyvox_core::session::supervisor::Supervisor;
use anyvox_core::vad::SpeechChange;
use anyvox_core::vad::energy::EnergyVad;
use anyvox_testkit::fake_clock::FakeClock;
use anyvox_testkit::fake_session::{FakeConnector, OpenBehavior};
use anyvox_testkit::onset::first_onset;
use anyvox_testkit::signals;

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const ONSET: f32 = 0.02;

fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

fn uplink_route(route: SendRoute) -> UplinkRoute {
    match route {
        SendRoute::Discard => UplinkRoute::Discard,
        SendRoute::Hold => UplinkRoute::Hold,
        SendRoute::Send(_) => UplinkRoute::Send,
    }
}

/// One second of quiet, two of speech, then silence; the session is ready
/// only at 5.2 s, after the speech and its 2 s tail.
#[test]
fn phrase_held_until_a_late_ready_is_sent_before_the_stream_ends() {
    let clock = FakeClock::new();
    let (connector, handle) = FakeConnector::with_clock(clock.clone());
    handle.set_open_behavior(OpenBehavior::Pending);
    let connector: Arc<dyn TranslationConnector> = Arc::new(connector);
    let config = SessionConfig {
        target_language: LanguageCode::new("en").expect("valid code"),
        voice: VoiceChoice::Reproduced,
    };
    let mut sup = Supervisor::new(
        connector,
        Arc::new(clock.clone()),
        RenewalGate::new(),
        config,
        Policy::default(),
        Notify::noop(),
    );
    sup.enable();
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());

    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::speech_like(RATE, secs(2.0), 7);
    let pause = signals::silence(RATE, secs(8.0));
    let signal = signals::concat(&[&quiet, &speech, &pause]);
    let ready_at = Duration::from_millis(5_200);
    let mut ready_sent = false;

    for (index, part) in signal.chunks(BLOCK_SAMPLES).enumerate() {
        clock.advance(BLOCK_DURATION);
        let elapsed = BLOCK_DURATION * u32::try_from(index + 1).expect("short signal");
        if !ready_sent && elapsed >= ready_at {
            let session = handle.last().expect("opened on speech");
            assert!(
                session.sent_chunks().is_empty(),
                "nothing sent before Ready"
            );
            session.emit(SessionEvent::Ready);
            ready_sent = true;
        }
        let mut block = AudioBlock::silence();
        block.samples_mut()[..part.len()].copy_from_slice(part);
        let route = sup.route();
        let report = uplink.process(&block, uplink_route(route), sup.sender());
        match report.speech {
            Some(SpeechChange::Started) => sup.speech_started(),
            Some(SpeechChange::Ended) => sup.speech_ended(),
            None => {}
        }
        if matches!(route, SendRoute::Send(_)) && uplink.queued_chunks() == 0 {
            sup.held_audio_sent();
        }
        sup.poll();
    }

    assert!(ready_sent);
    assert_eq!(handle.opened(), 1);
    assert_eq!(uplink.dropped_chunks(), 0, "nothing dropped while holding");
    let session = handle.last().expect("opened");
    let log = session.sent_log();
    assert!(!log.is_empty(), "the held phrase was sent");
    let sent: Vec<f32> = session.sent_samples().into_iter().map(i16_to_f32).collect();
    assert!(first_onset(&sent, ONSET).is_some(), "the speech was sent");
    let sent_duration = Duration::from_secs_f64(sent.len() as f64 / f64::from(UPLINK_SAMPLE_RATE));
    assert!(
        sent_duration >= secs(2.0),
        "only {sent_duration:?} of audio sent"
    );

    let ends = session.audio_stream_ends();
    assert_eq!(ends.len(), 1, "one end of stream");
    let last_chunk = log.last().expect("checked").at;
    assert!(
        ends[0] >= last_chunk,
        "stream ended at {:?}, before the last chunk at {last_chunk:?}",
        ends[0]
    );
    assert_eq!(sup.state(), SessionState::Idle);
}
