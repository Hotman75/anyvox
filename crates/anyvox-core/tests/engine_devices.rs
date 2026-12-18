//! J1-15: microphone unplugged then plugged back during a session.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::direction::Direction;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::{DeviceFlow, DeviceId, DeviceKind};
use anyvox_core::session::state::SessionState;
use anyvox_testkit::fake_devices::device;
use anyvox_testkit::signals;
use engine_support::{CABLE, Echo, Harness, MIC, block_peaks};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

/// The cable is gone before speaking: the session streams all the same, and
/// the error stays until the cable is back.
#[test]
fn missing_output_is_told_while_the_session_streams() {
    let mut h = Harness::new();
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.5]);
    h.devices.remove_device(&DeviceId::new(CABLE));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_with(&signals::speech_like(RATE, secs(2.0), 4), |h| echo.serve(h));
    let outbound = &h.snapshot().outbound;
    assert_eq!(outbound.state, SessionState::Streaming);
    assert_eq!(outbound.last_error, Some(ErrorCode::DeviceNotFound));

    // Not needed for a while, then needed again: told anew.
    h.command(EngineCommand::SetCallScope(CallScope::Other));
    h.run_with(&signals::silence(RATE, secs(0.1)), |h| echo.serve(h));
    assert_eq!(h.snapshot().outbound.last_error, None, "not needed");
    h.command(EngineCommand::SetCallScope(CallScope::Mine));
    h.run_with(&signals::silence(RATE, secs(0.1)), |h| echo.serve(h));
    assert_eq!(
        h.snapshot().outbound.last_error,
        Some(ErrorCode::DeviceNotFound)
    );

    h.devices.add_device(device(
        CABLE,
        DeviceFlow::Render,
        DeviceKind::Virtual,
        false,
    ));
    h.run_with(&signals::silence(RATE, secs(1.0)), |h| echo.serve(h));
    assert_eq!(h.snapshot().outbound.last_error, None, "back");
}

/// The microphone disappears mid-sentence: the error is reported, the cable
/// keeps its cadence (silence, never dry), the session stays open. Plugged
/// back, the microphone is reopened and speech flows to the same session.
#[test]
fn unplugged_microphone_resumes_on_the_same_session() {
    let mut h = Harness::new();
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.5]);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_with(&signals::speech_like(RATE, secs(1.5), 4), |h| echo.serve(h));
    let session = h.service.last().expect("opened on speech");
    let sent_before = session.sent_chunks().len();
    assert!(sent_before > 0);

    h.devices.remove_device(&DeviceId::new(MIC));
    let played_before = h.played().len();
    h.run_with(&signals::silence(RATE, secs(1.0)), |h| echo.serve(h));
    assert!(h.events.contains(&EngineEvent::Error {
        direction: Some(Direction::Outbound),
        code: ErrorCode::DeviceLost,
    }));
    assert!(h.events.contains(&EngineEvent::DevicesChanged));
    assert_eq!(
        h.snapshot().outbound.last_error,
        Some(ErrorCode::DeviceLost)
    );
    assert!(h.snapshot().devices.capture.is_empty());
    assert_eq!(h.played().len() - played_before, 100 * 480, "cadence kept");
    assert!(!session.is_closed(), "session kept while the mic is away");
    assert_eq!(
        h.cable().expect("open").gaps(),
        Vec::new(),
        "cable never dry"
    );

    h.devices
        .add_device(device(MIC, DeviceFlow::Capture, DeviceKind::Physical, true));
    let speech = signals::speech_like(RATE, secs(2.0), 6);
    h.run_with(&speech, |h| echo.serve(h));
    h.run_with(&signals::silence(RATE, secs(1.0)), |h| echo.serve(h));
    let second_capture = h.devices.capture(&DeviceId::new(MIC)).expect("reopened");
    assert_eq!(second_capture.pending(), 0, "the new stream is read");
    assert_eq!(h.service.opened(), 1, "same session");
    assert!(
        session.sent_chunks().len() >= sent_before + 15,
        "speech flows again"
    );
    assert_eq!(h.snapshot().outbound.last_error, None, "recovered");
    let peaks = block_peaks(&h.played());
    assert!(
        peaks
            .iter()
            .rev()
            .take(150)
            .any(|p| (*p - 0.5).abs() < 0.03)
    );
}
