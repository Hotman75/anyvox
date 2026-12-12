//! J1-15: the virtual microphone keeps its cadence whatever the
//! microphone does: a running microphone that delivers nothing, or blocks
//! delivered late in bursts.

mod engine_support;

use std::time::Duration;

use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::ports::devices::DeviceId;
use anyvox_testkit::signals;
use engine_support::{Harness, MIC};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

/// A microphone still running but delivering no block (a stalled driver)
/// does not starve the cable: blocks of silence keep it fed.
#[test]
fn stalled_microphone_keeps_the_cable_fed() {
    let mut h = Harness::new();
    let tone = signals::sine(RATE, 300.0, 0.3, Duration::from_secs(1));
    h.run(&tone);
    let cable = h.cable().expect("cable open");
    let before = cable.gaps().len();
    for _ in 0..30 {
        h.step(&[]);
    }
    h.run(&tone);
    assert_eq!(
        cable.gaps().len(),
        before,
        "cable ran dry: {:?}",
        cable.gaps()
    );
}

/// Blocks delivered five at a time, 50 ms late for the first: everything is
/// processed, in order, and the cable is not starved.
#[test]
fn bursts_from_the_microphone_are_caught_up() {
    let mut h = Harness::new();
    let tone = signals::sine(RATE, 300.0, 0.3, Duration::from_secs(1));
    h.run(&tone);
    let cable = h.cable().expect("cable open");
    let mic = h.devices.capture(&DeviceId::new(MIC)).expect("mic open");
    let before = cable.gaps().len();
    let written = cable.written_count();
    for burst in tone.chunks(5 * BLOCK_SAMPLES) {
        for _ in 0..4 {
            h.step(&[]);
        }
        mic.push(burst);
        h.step(&[]);
    }
    assert_eq!(mic.pending(), 0, "every block read");
    let expected = (tone.len() as u64) - 4 * BLOCK_SAMPLES as u64;
    assert!(
        cable.written_count() - written >= expected,
        "{} samples written for {} pushed",
        cable.written_count() - written,
        tone.len()
    );
    assert!(
        cable.gaps().len() - before <= 1,
        "cable ran dry: {:?}",
        cable.gaps()
    );
}
