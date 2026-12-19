//! J1-15: the translation switch takes effect on the cable within 100 ms.

mod engine_support;

use std::time::{Duration, Instant};

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::snapshot::OutputRoute;
use anyvox_core::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::engine::worker;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::{CABLE, Harness, block_peaks, tone, worker_deps};

const RATE: u32 = INTERNAL_SAMPLE_RATE;
const LIMIT: Duration = Duration::from_millis(100);

/// Samples compared at each end of a block: over half a period of the tone.
const FADE_SAMPLES: usize = 48;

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

/// Cut and resume are complete after the very next engine turn: the
/// command alone changes the route, and the block that turn writes to the
/// cable already fades the tone out, or back in.
#[test]
fn cut_and_resume_take_effect_in_the_next_turn() {
    let mut h = Harness::new();
    let tone = signals::sine(RATE, 300.0, 0.3, BLOCK_DURATION);
    for _ in 0..200 {
        h.step(&tone);
    }
    for round in 0..3 {
        for (on, route_is_original) in [(true, false), (false, true)] {
            h.command(EngineCommand::ToggleTranslation);
            h.step(&tone);
            let snapshot = h.snapshot();
            assert_eq!(snapshot.translation_enabled, on, "round {round}");
            assert_eq!(
                snapshot.outbound.output == OutputRoute::Original,
                route_is_original,
                "round {round}"
            );
            let written = h.cable().expect("cable opened").written();
            let turn = &written[written.len() - BLOCK_SAMPLES..];
            let begin = block_peaks(&turn[..FADE_SAMPLES])[0];
            let end = block_peaks(&turn[BLOCK_SAMPLES - FADE_SAMPLES..])[0];
            if on {
                assert!(end < begin * 0.75, "round {round}: {begin} to {end}");
            } else {
                assert!(end > begin + 0.05, "round {round}: {begin} to {end}");
            }
            for _ in 0..20 {
                h.step(&tone);
            }
        }
    }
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

/// Stopped in the middle of a translation and started again at once: the
/// old session is closed, another one is opened, and what the old one still
/// had to say is never heard.
#[test]
fn nothing_of_the_old_translation_is_heard_after_a_restart() {
    let mut h = Harness::new();
    // The service takes its time to confirm that the old session ended.
    h.service.set_slow_close(true);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::speech_like(RATE, Duration::from_secs(1), 5));
    let old = h.service.last().expect("opened");
    old.emit(SessionEvent::Audio(tone(0.5, Duration::from_secs(3))));
    h.run(&signals::silence(RATE, Duration::from_secs(1)));
    let loud = |samples: &[f32]| block_peaks(samples).into_iter().any(|peak| peak > 0.01);
    assert!(loud(&h.played()), "the translation was being heard");

    h.command(EngineCommand::SetTranslationEnabled(false));
    assert!(old.closed_by_client(), "a stop ends the session");
    h.run(&signals::silence(RATE, Duration::from_millis(200)));
    h.command(EngineCommand::SetTranslationEnabled(true));
    let restarted = h.played().len();
    old.emit(SessionEvent::Audio(tone(0.5, Duration::from_secs(1))));
    h.run(&signals::silence(RATE, Duration::from_secs(1)));
    assert!(
        !loud(&h.played()[restarted..]),
        "the old translation came back"
    );

    h.service.finish_closes();
    h.run(&signals::speech_like(RATE, Duration::from_secs(1), 6));
    assert_eq!(h.service.opened(), 2, "a new session");
}
