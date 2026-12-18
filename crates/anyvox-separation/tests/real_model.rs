//! With the real runtime and model, which are not in the repository. Run by
//! hand, `ANYVOX_SEPARATION_DIR` naming their folder:
//! `cargo test -p anyvox-separation --release -- --ignored`.

use std::thread;
use std::time::{Duration, Instant};

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::format::BLOCK_DURATION;
use anyvox_core::ports::separator::{SeparatorState, VoiceSeparation, VoiceSeparator};
use anyvox_core::ports::voice_print::{PRINT_BLOCKS, VoicePrinter, VoicePrints};
use anyvox_separation::{LocalSeparation, LocalVoicePrints};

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

/// A printer at work.
fn printing() -> Box<dyn VoicePrinter> {
    let folder = std::env::var_os("ANYVOX_SEPARATION_DIR").expect("the folder of the files");
    let prints = LocalVoicePrints::new(folder);
    assert!(prints.is_available());
    let printer = prints.open().expect("available");
    let start = Instant::now();
    while printer.state() == SeparatorState::Preparing {
        assert!(start.elapsed() < Duration::from_secs(30));
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(printer.state(), SeparatorState::Running);
    printer
}

#[test]
#[ignore = "needs the runtime and the model"]
fn prints_come_in_order_at_the_pace_of_a_call() {
    drop(printing());
    let mut printer = printing();
    let mut prints = Vec::new();
    let start = Instant::now();
    for index in 0..BLOCKS {
        thread::sleep((BLOCK_DURATION * index).saturating_sub(start.elapsed()));
        let block = std::array::from_fn(|n| {
            let t = (index as usize * 480 + n) as f32 / 48_000.0;
            let tone = |hz: f32| (std::f32::consts::TAU * hz * t).sin();
            0.2 * tone(180.0) * tone(3.0) + 0.1 * tone(310.0) * tone(2.0)
        });
        printer.push(&AudioBlock::from_array(block));
        prints.extend(std::iter::from_fn(|| printer.take()));
    }
    assert_eq!(printer.state(), SeparatorState::Running);
    // One may still be on its way.
    assert!(prints.len() + 1 >= BLOCKS as usize / PRINT_BLOCKS);
    for print in &prints {
        let norm = print.values.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-3, "{norm}");
        assert_eq!(print.values.len(), prints[0].values.len());
    }
}
