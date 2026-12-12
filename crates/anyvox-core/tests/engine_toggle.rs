//! J1-15: the translation switch takes effect on the cable within 100 ms.

mod engine_support;

use std::time::{Duration, Instant};

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::snapshot::OutputRoute;
use anyvox_core::audio::format::{BLOCK_DURATION, INTERNAL_SAMPLE_RATE};
use anyvox_core::engine::worker;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::{CABLE, Harness, block_peaks, worker_deps};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const LIMIT: Duration = Duration::from_millis(100);

/// Steps until the block the cable just played satisfies `done`.
fn steps_until(h: &mut Harness, tone: &[f32], done: impl Fn(f32) -> bool) -> u32 {
    for step in 1..=50 {
        h.step(tone);
        let last = *block_peaks(&h.played()).last().expect("played");
        if done(last) {
            return step;
        }
    }
    panic!("never switched");
}

/// A steady tone on the microphone (never taken for speech once the noise
/// floor has adapted): the cable goes silent when translation is switched
/// on and hears the tone again when it is switched off, each time within
/// 100 ms of the command, the cable's own queue included.
#[test]
fn switch_reaches_the_cable_within_100_ms() {
    let mut h = Harness::new();
    let tone = signals::sine(RATE, 300.0, 0.3, BLOCK_DURATION);
    for _ in 0..200 {
        h.step(&tone);
    }
    assert!(*block_peaks(&h.played()).last().expect("played") > 0.25);

    for round in 0..3 {
        h.command(EngineCommand::ToggleTranslation);
        assert!(h.snapshot().translation_enabled, "round {round}");
        assert_ne!(h.snapshot().outbound.output, OutputRoute::Original);
        let steps = steps_until(&mut h, &tone, |peak| peak < 1e-3);
        assert!(BLOCK_DURATION * steps <= LIMIT, "on after {steps} blocks");

        h.command(EngineCommand::ToggleTranslation);
        assert!(!h.snapshot().translation_enabled);
        assert_eq!(h.snapshot().outbound.output, OutputRoute::Original);
        let steps = steps_until(&mut h, &tone, |peak| peak > 0.25);
        assert!(BLOCK_DURATION * steps <= LIMIT, "off after {steps} blocks");
    }
    assert_eq!(h.service.opened(), 0, "a steady tone is not speech");
}

/// Through the real engine thread: the snapshot shows the switch within
/// 100 ms of the command being sent.
#[test]
fn worker_applies_the_switch_within_100_ms() {
    let (deps, devices, _service) = worker_deps();
    let (handle, events, worker) = worker::spawn(deps, Policy::default()).expect("started");
    assert!(!handle.snapshot().translation_enabled);
    assert!(
        devices.render(&DeviceId::new(CABLE)).is_some(),
        "cable opened"
    );

    let sent = Instant::now();
    assert!(handle.toggle());
    loop {
        let snapshot = handle.snapshot();
        if snapshot.translation_enabled && snapshot.outbound.output != OutputRoute::Original {
            break;
        }
        assert!(
            sent.elapsed() < LIMIT,
            "not applied after {:?}",
            sent.elapsed()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    let announced = std::iter::from_fn(|| events.recv_timeout(Duration::from_secs(1)).ok())
        .any(|e| e == EngineEvent::TranslationEnabledChanged(true));
    assert!(announced);
    drop(worker);
    assert!(!handle.send(EngineCommand::ToggleTranslation), "stopped");
}
