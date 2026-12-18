//! With the real runtime and model, which are not in the repository. Run by
//! hand, `ANYVOX_SEPARATION_DIR` naming their folder:
//! `cargo test -p anyvox-separation --release -- --ignored`.

use std::thread;
use std::time::{Duration, Instant};

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::format::BLOCK_DURATION;
use anyvox_core::ports::voice_print::{PRINT_BLOCKS, PrinterState, VoicePrinter, VoicePrints};
use anyvox_separation::LocalVoicePrints;

/// Length of the sound pushed at the pace of a call.
const BLOCKS: u32 = 1_000;

/// A printer at work.
fn printing() -> Box<dyn VoicePrinter> {
    let folder = std::env::var_os("ANYVOX_SEPARATION_DIR").expect("the folder of the files");
    let prints = LocalVoicePrints::new(folder);
    assert!(prints.is_available());
    let printer = prints.open().expect("available");
    let start = Instant::now();
    while printer.state() == PrinterState::Preparing {
        assert!(start.elapsed() < Duration::from_secs(30));
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(printer.state(), PrinterState::Running);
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
    assert_eq!(printer.state(), PrinterState::Running);
    // One may still be on its way.
    assert!(prints.len() + 1 >= BLOCKS as usize / PRINT_BLOCKS);
    for print in &prints {
        let norm = print.values.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-3, "{norm}");
        assert_eq!(print.values.len(), prints[0].values.len());
    }
}
