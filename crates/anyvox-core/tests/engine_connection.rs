//! J2-12: connection quality. "Weak" is shown live without cutting
//! anything and goes back to normal; "unavailable" comes with its cause;
//! each closure the adapter classifies ends in its cause code.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::connection::{ConnectionQuality, UnavailableCause, WeakCause};
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::direction::Direction;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_testkit::fake_session::OpenBehavior;
use anyvox_testkit::signals;
use engine_support::{Echo, Harness};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

/// Steps `duration` of speech while serving `echo`.
fn talk(h: &mut Harness, echo: &mut Echo, duration: Duration) {
    let speech = signals::speech_like(RATE, duration, 3);
    for block in speech.chunks(BLOCK_SAMPLES) {
        echo.serve(h);
        h.step(block);
    }
}

/// Outbound qualities published, in order.
fn qualities(h: &Harness) -> Vec<ConnectionQuality> {
    h.events
        .iter()
        .filter_map(|e| match e {
            EngineEvent::ConnectionChanged {
                direction: Direction::Outbound,
                quality,
            } => Some(*quality),
            _ => None,
        })
        .collect()
}

fn translating() -> (Harness, Echo) {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.3]);
    echo.answer_silence = false;
    (h, echo)
}

/// Phrases of 2 s of speech, each followed by 6 s of silence, while
/// serving `echo`.
fn phrases(h: &mut Harness, echo: &mut Echo, count: u64) {
    let speech = signals::speech_like(RATE, Duration::from_secs(2), 5);
    let pause = signals::silence(RATE, Duration::from_secs(6));
    for _ in 0..count {
        for block in signals::concat(&[&speech, &pause]).chunks(BLOCK_SAMPLES) {
            echo.serve(h);
            h.step(block);
        }
    }
}

/// Translation arriving 5 s after each phrase began is "weak" while it
/// lasts, without closing the session; back to normal once the service is
/// quick again.
#[test]
fn slow_translation_is_weak_then_normal_without_cutting() {
    let (mut h, mut echo) = translating();
    phrases(&mut h, &mut echo, 1);
    assert_eq!(h.snapshot().outbound.connection, ConnectionQuality::Normal);

    echo.delay = Duration::from_secs(5);
    phrases(&mut h, &mut echo, 2);
    assert_eq!(
        h.snapshot().outbound.connection,
        ConnectionQuality::Weak(WeakCause::Slow)
    );

    echo.delay = Duration::from_millis(300);
    phrases(&mut h, &mut echo, 4);
    assert_eq!(h.snapshot().outbound.connection, ConnectionQuality::Normal);
    assert_eq!(
        qualities(&h),
        [
            ConnectionQuality::Weak(WeakCause::Slow),
            ConnectionQuality::Normal
        ]
    );
    assert_eq!(h.service.opened(), 1, "the session was never cut");
    assert!(!h.service.sessions()[0].is_closed());
}

/// Connections lost three times in two minutes (a lossy network): "weak",
/// translation going on each time; normal again once the losses are old.
#[test]
fn repeated_losses_are_weak_then_normal() {
    let (mut h, mut echo) = translating();
    for _ in 0..3 {
        talk(&mut h, &mut echo, Duration::from_secs(10));
        let live = h.service.last().expect("a session");
        live.emit(SessionEvent::Closed(CloseReason::Network));
    }
    talk(&mut h, &mut echo, Duration::from_secs(10));
    assert_eq!(
        h.snapshot().outbound.connection,
        ConnectionQuality::Weak(WeakCause::Network)
    );
    assert_eq!(h.service.opened(), 4, "reconnected each time");

    talk(&mut h, &mut echo, Duration::from_secs(120));
    assert_eq!(h.snapshot().outbound.connection, ConnectionQuality::Normal);
    assert!(h.played().iter().any(|s| s.abs() > 0.1));
}

/// The network cut: attempts time out ("no Internet"); back to normal once
/// the network returns and the audio held meanwhile is played.
#[test]
fn network_cut_is_unavailable_then_normal() {
    let (mut h, mut echo) = translating();
    talk(&mut h, &mut echo, Duration::from_secs(5));
    h.service
        .set_open_behavior(OpenBehavior::Fail(CloseReason::Offline));
    let live = h.service.last().expect("a session");
    live.emit(SessionEvent::Closed(CloseReason::Offline));
    talk(&mut h, &mut echo, Duration::from_secs(20));
    assert_eq!(
        h.snapshot().outbound.connection,
        ConnectionQuality::Unavailable(UnavailableCause::NoInternet)
    );

    // The network is back. The audio held during the cut comes back late
    // (weak for a while); once the user pauses, all is normal again.
    h.service.set_open_behavior(OpenBehavior::Ready);
    phrases(&mut h, &mut echo, 6);
    assert_eq!(h.snapshot().outbound.connection, ConnectionQuality::Normal);
    assert!(h.played().iter().any(|s| s.abs() > 0.1));
}

/// A refused model, language or region, or a key or project to put right on the
/// service's side: nothing is tried again alone, but switching off and on is a retry, and works once the refusal is over.
#[test]
fn a_refusal_fixed_elsewhere_is_tried_again_when_switched_back_on() {
    for reason in [
        CloseReason::ModelUnavailable,
        CloseReason::Configuration,
        CloseReason::RegionUnsupported,
        CloseReason::KeyRejected,
        CloseReason::VerificationRequired,
        CloseReason::BillingStopped,
    ] {
        let (mut h, mut echo) = translating();
        h.service.set_open_behavior(OpenBehavior::Fail(reason));
        talk(&mut h, &mut echo, Duration::from_secs(5));
        h.service.set_open_behavior(OpenBehavior::Ready);
        let opened = h.service.opened();
        talk(&mut h, &mut echo, Duration::from_secs(5));
        assert_eq!(h.service.opened(), opened, "{reason:?}: not alone");

        h.command(EngineCommand::SetTranslationEnabled(false));
        h.command(EngineCommand::SetTranslationEnabled(true));
        phrases(&mut h, &mut echo, 2);
        assert!(h.service.opened() > opened, "{reason:?}: tried again");
        assert_eq!(h.snapshot().outbound.connection, ConnectionQuality::Normal);
    }
}

/// Each refusal of the service, as the adapter classifies it, ends in its
/// cause code.
#[test]
fn each_cause_has_its_code() {
    let cases = [
        (CloseReason::Offline, UnavailableCause::NoInternet),
        (CloseReason::Network, UnavailableCause::ServiceUnreachable),
        (
            CloseReason::ServiceUnavailable,
            UnavailableCause::ServiceUnreachable,
        ),
        (CloseReason::Protocol, UnavailableCause::ServiceUnreachable),
        (CloseReason::KeyRejected, UnavailableCause::KeyRejected),
        (
            CloseReason::VerificationRequired,
            UnavailableCause::VerificationRequired,
        ),
        (
            CloseReason::BillingStopped,
            UnavailableCause::BillingStopped,
        ),
        (CloseReason::KeyMissing, UnavailableCause::KeyMissing),
        (CloseReason::Quota, UnavailableCause::Quota),
        (
            CloseReason::Configuration,
            UnavailableCause::LanguageUnsupported,
        ),
        (
            CloseReason::RegionUnsupported,
            UnavailableCause::RegionUnsupported,
        ),
        (
            CloseReason::ModelUnavailable,
            UnavailableCause::ModelUnavailable,
        ),
    ];
    for (reason, cause) in cases {
        let (mut h, mut echo) = translating();
        h.service.set_open_behavior(OpenBehavior::Fail(reason));
        talk(&mut h, &mut echo, Duration::from_secs(20));
        let quality = h.snapshot().outbound.connection;
        assert_eq!(
            quality,
            ConnectionQuality::Unavailable(cause),
            "{reason:?} gave {quality:?}"
        );
        assert!(!cause.as_str().is_empty());
    }
}
