//! `anyvox-cli speak --to file:<path>`: a WAV file goes through the engine
//! and the local fake server, and the translation is saved as a WAV file.

mod run_support;

use std::process::Command;

use anyvox_testkit::wav::read_wav;
use run_support::{
    INJECTED_LATENCY_MS, assert_translated, expect_success, scratch_dir, write_speech,
};

fn speak(input: &std::path::Path, target: &std::path::Path) -> std::process::Output {
    let latency = INJECTED_LATENCY_MS.to_string();
    Command::new(env!("CARGO_BIN_EXE_anyvox-cli"))
        .args(["speak", "--input"])
        .arg(input)
        .args(["--languages", "fr:en", "--tail-secs", "3"])
        .args(["--latency-ms", &latency, "--to"])
        .arg(format!("file:{}", target.display()))
        .output()
        .expect("cli started")
}

#[test]
fn the_translation_is_saved_without_overwriting() {
    let dir = scratch_dir("speak-file");
    let input_path = dir.join("in.wav");
    let target = dir.join("voice.wav");
    write_speech(&input_path);

    let stdout = expect_success(&speak(&input_path, &target));
    assert_translated(&stdout);
    let saved = read_wav(&target).expect("recording written");
    assert_eq!(saved.sample_rate, 24_000);
    // About the 3 s of speech the fake answers, silence dropped.
    let seconds = saved.samples.len() as f64 / 24_000.0;
    assert!((1.5..=4.5).contains(&seconds), "{seconds} s");
    assert!(saved.samples.iter().any(|s| s.abs() > 0.1));

    // A second run never replaces the first file.
    let first = std::fs::read(&target).expect("first kept");
    let stdout = expect_success(&speak(&input_path, &target));
    assert!(stdout.contains("voice (2).wav"), "{stdout}");
    assert_eq!(std::fs::read(&target).expect("still there"), first);
    assert!(dir.join("voice (2).wav").exists());
    // The folder is not printed.
    assert!(!stdout.contains(&dir.display().to_string()), "{stdout}");

    let _ = std::fs::remove_dir_all(&dir);
}
