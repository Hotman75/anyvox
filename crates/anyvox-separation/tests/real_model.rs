//! With the real runtime and model, which are not in the repository. Run by
//! hand, `ANYVOX_SEPARATION_DIR` naming their folder:
//! `cargo test -p anyvox-separation --release -- --ignored`.

use std::thread;
use std::time::{Duration, Instant};

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::format::BLOCK_DURATION;
use anyvox_core::ports::separator::{SeparatorState, VoiceSeparation, VoiceSeparator};
use anyvox_separation::LocalSeparation;

/// Length of the sound pushed at the pace of a call.
const BLOCKS: u32 = 1_000;

/// A separator at work.
fn running() -> Box<dyn VoiceSeparator> {
    let folder = std::env::var_os("ANYVOX_SEPARATION_DIR").expect("the folder of the files");
    let separation = LocalSeparation::new(folder);
    assert!(separation.is_available());
    let separator = separation.open().expect("available");
    let start = Instant::now();
    while separator.state() == SeparatorState::Preparing {
        assert!(start.elapsed() < Duration::from_secs(30));
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(separator.state(), SeparatorState::Running);
    separator
}

#[test]
#[ignore = "needs the runtime and the model"]
fn it_opens_again_in_the_same_process() {
    drop(running());
    drop(running());
}

/// Fails on a computer already busy: the engine then falls back.
#[test]
#[ignore = "needs the runtime, the model and an idle computer"]
fn it_keeps_up_with_a_call() {
    let mut separator = running();
    let delay = separator.delay().as_millis() / BLOCK_DURATION.as_millis();
    let mut voices = [AudioBlock::silence(), AudioBlock::silence()];
    let (mut out, mut late) = (0_u128, 0);
    let start = Instant::now();
    for index in 0..BLOCKS {
        thread::sleep((BLOCK_DURATION * index).saturating_sub(start.elapsed()));
        let block = std::array::from_fn(|n| {
            let t = (index as usize * 480 + n) as f32 / 48_000.0;
            let tone = |hz: f32| (std::f32::consts::TAU * hz * t).sin();
            0.2 * tone(180.0) * tone(3.0) + 0.1 * tone(310.0) * tone(2.0)
        });
        separator.push(&AudioBlock::from_array(block));
        while separator.take(&mut voices) {
            out += 1;
        }
        if out + delay < u128::from(index) {
            late += 1;
        }
    }
    assert_eq!(separator.state(), SeparatorState::Running);
    assert!(late < BLOCKS / 50, "{late} blocks late");
}
