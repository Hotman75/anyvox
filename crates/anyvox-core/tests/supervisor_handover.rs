//! J1-15 through the supervisor alone, at 10 ms resolution: the end of an
//! audio stream held back by a full queue, and translated audio received
//! while a drained session times out.

use std::sync::Arc;
use std::time::Duration;

use anyvox_core::config::languages::LanguageCode;
use anyvox_core::config::voices::VoiceChoice;
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::translation::{SessionConfig, SessionEvent};
use anyvox_core::session::action::SendRoute;
use anyvox_core::session::gate::RenewalGate;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::BlockCause;
use anyvox_core::session::supervisor::{Supervisor, SupervisorOutput};
use anyvox_testkit::fake_clock::FakeClock;
use anyvox_testkit::fake_session::{FakeConnector, FakeConnectorHandle, OpenBehavior};

const STEP: Duration = Duration::from_millis(10);

fn config(language: &str) -> SessionConfig {
    SessionConfig {
        target_language: LanguageCode::new(language).expect("valid code"),
        voice: VoiceChoice::Reproduced,
    }
}

struct Setup {
    clock: FakeClock,
    service: FakeConnectorHandle,
    sup: Supervisor,
}

/// Translation on, the user speaking on a live session.
fn speaking() -> Setup {
    let clock = FakeClock::new();
    let (connector, service) = FakeConnector::with_clock(clock.clone());
    service.set_open_behavior(OpenBehavior::Ready);
    let mut sup = Supervisor::new(
        Arc::new(connector),
        Arc::new(clock.clone()),
        RenewalGate::new(),
        config("en"),
        Policy::default(),
        Notify::noop(),
    );
    sup.enable();
    sup.speech_started();
    let mut setup = Setup {
        clock,
        service,
        sup,
    };
    setup.wait(Duration::from_millis(50));
    assert!(matches!(setup.sup.route(), SendRoute::Send(_)));
    setup.sup.held_audio_sent();
    setup
}

impl Setup {
    fn wait(&mut self, duration: Duration) {
        for _ in 0..duration.as_millis() / STEP.as_millis() {
            self.clock.advance(STEP);
            self.sup.poll();
        }
    }

    /// Speech ends, and the send tail runs out while the queue is full: the
    /// end of the stream is held back.
    fn end_held_back(&mut self) {
        let session = self.service.last().expect("opened");
        session.set_send_capacity(Some(0));
        self.sup.speech_ended();
        // No translated sound yet: the tail waits for the first answer.
        self.wait(Policy::default().first_audio_wait + Duration::from_millis(100));
        assert!(session.end_stream_attempts() >= 1, "end tried");
        assert!(session.audio_stream_ends().is_empty(), "end held back");
    }

    fn outputs(&mut self) -> Vec<SupervisorOutput> {
        std::iter::from_fn(|| self.sup.next_output()).collect()
    }
}

/// Speech resumes on the same session before the held end could go out:
/// the end is dropped, the stream is not ended in the middle of speech.
#[test]
fn held_back_end_is_dropped_when_speech_resumes() {
    let mut s = speaking();
    s.end_held_back();
    s.sup.speech_started();
    let session = s.service.last().expect("opened");
    session.set_send_capacity(None);
    s.wait(Duration::from_millis(500));
    assert_eq!(s.service.opened(), 1, "same session");
    assert!(
        session.audio_stream_ends().is_empty(),
        "stream ended while speaking"
    );
}

/// A session closed with its end still held back is not sent the end.
#[test]
fn held_back_end_is_not_retried_on_a_closing_session() {
    let mut s = speaking();
    s.end_held_back();
    let session = s.service.last().expect("opened");
    s.sup.block(BlockCause::Budget);
    let attempts = session.end_stream_attempts();
    s.wait(Duration::from_millis(200));
    assert_eq!(session.end_stream_attempts(), attempts, "end retried");
}

/// Session A, replaced after a language change, sends sound once its drain
/// has run past its limit: that sound is passed on before A is let go, not
/// dropped as coming from a session no longer played. A, fed silence
/// during its drain, has its stream ended only then.
#[test]
fn audio_ending_a_drain_is_played() {
    let mut s = speaking();
    let a = s.service.last().expect("opened");
    let a_route = s.sup.route();
    s.sup.speech_ended();
    s.sup.set_config(config("de"));
    for _ in 0..500 {
        s.wait(STEP);
        if s.service.opened() == 2 && s.sup.route() != a_route {
            break;
        }
    }
    assert_eq!(s.service.opened(), 2, "replacement opened");
    assert_ne!(s.sup.route(), a_route, "switched to B");
    assert!(a.audio_stream_ends().is_empty(), "A fed during its drain");
    s.outputs();

    s.clock
        .advance(Policy::default().drain_max + Duration::from_secs(1));
    assert!(a.emit(SessionEvent::Audio(vec![8_000; 240])));
    s.sup.poll();
    let translated = s
        .outputs()
        .iter()
        .filter(|o| matches!(o, SupervisorOutput::Translated(_)))
        .count();
    assert_eq!(translated, 1, "A's last sound played");
    assert_eq!(a.audio_stream_ends().len(), 1, "A's stream ended at last");
}

/// The played session changes when A's drain ends and B is played: the
/// engine is told, so B's first sound starts a new response (no hole
/// counted against A's, B's leading zeros not kept as a pause).
#[test]
fn a_change_of_played_session_is_announced() {
    let mut s = speaking();
    let announced = |outputs: &[SupervisorOutput]| {
        outputs
            .iter()
            .filter(|o| matches!(o, SupervisorOutput::PlayedSessionChanged))
            .count()
    };
    assert_eq!(announced(&s.outputs()), 1, "the first session is played");
    s.sup.speech_ended();
    s.sup.set_config(config("de"));
    let mut seen = 0;
    for _ in 0..1_500 {
        s.wait(STEP);
        seen += announced(&s.outputs());
        if s.service.opened() == 2 && seen > 0 {
            break;
        }
    }
    assert_eq!(s.service.opened(), 2, "replacement opened");
    assert_eq!(seen, 1, "B played once A is done");
}

/// A language change during speech: B takes the audio at once, A is sent
/// silence at real time (one 100 ms chunk per 100 ms) so that it finishes
/// its translation, then its stream is ended once, and nothing is sent to
/// it afterwards.
#[test]
fn a_replaced_session_is_fed_silence_at_real_time() {
    let mut s = speaking();
    let a = s.service.last().expect("opened");
    let a_route = s.sup.route();
    s.sup.set_config(config("de"));
    for _ in 0..500 {
        s.wait(STEP);
        if s.service.opened() == 2 && s.sup.route() != a_route {
            break;
        }
    }
    assert!(
        matches!(s.sup.route(), SendRoute::Send(_)),
        "B takes the audio during speech"
    );
    assert_ne!(s.sup.route(), a_route);
    let before = a.sent_chunks().len();
    s.wait(Duration::from_secs(1));
    let fed = &a.sent_chunks()[before..];
    assert!((9..=11).contains(&fed.len()), "{} chunks in 1 s", fed.len());
    assert!(fed.iter().flatten().all(|sample| *sample == 0), "silence");
    assert!(a.audio_stream_ends().is_empty(), "A still fed");

    s.wait(Policy::default().drain_wait + Duration::from_secs(1));
    assert_eq!(a.audio_stream_ends().len(), 1, "A's stream ended once");
    assert!(a.closed_by_client(), "A closed after its drain");
    let end = a.audio_stream_ends()[0];
    assert!(
        a.sent_log().iter().all(|chunk| chunk.at <= end),
        "nothing sent to A after its end"
    );
}
