//! `anyvox-cli run --to file`: a WAV file goes through the engine and the
//! local fake server into a WAV file, with no audio device involved.

mod run_support;

use std::process::Command;
use std::time::Duration;

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_testkit::assert_audio::{assert_finite, rms};
use anyvox_testkit::onset::first_onset;
use anyvox_testkit::signals;
use anyvox_testkit::wav::{read_wav, write_wav};
use run_support::{
    INJECTED_LATENCY_MS, assert_translated, expect_success, run_cli, scratch_dir, write_speech,
};

const ONSET_THRESHOLD: f32 = 0.05;

#[test]
fn file_is_translated_into_the_output_file() {
    let dir = scratch_dir("run-file");
    let input_path = dir.join("in.wav");
    let output_path = dir.join("out.wav");
    let input = write_speech(&input_path);

    let stdout = expect_success(&run_cli(&input_path, &output_path, "file"));
    // The speech went to the fake server, whose audio stream was ended.
    assert_translated(&stdout);

    let output = read_wav(&output_path).expect("output written");
    assert_eq!(output.sample_rate, INTERNAL_SAMPLE_RATE);
    assert_finite(&output.samples);
    // The engine wrote in real time for the whole run (input plus tail),
    // give or take start-up and shutdown.
    let expected = input.len() + 3 * INTERNAL_SAMPLE_RATE as usize;
    let second = INTERNAL_SAMPLE_RATE as usize;
    assert!(
        output.samples.len() + second >= expected && output.samples.len() <= expected + second,
        "output length {} for {expected} expected",
        output.samples.len()
    );
    // What the call hears is the fake's answer, not the microphone: it
    // starts at least the injected latency after the speech does.
    let input_onset = first_onset(&input, ONSET_THRESHOLD).expect("input has speech");
    let output_onset = first_onset(&output.samples, ONSET_THRESHOLD).expect("output has sound");
    let latency_samples = INJECTED_LATENCY_MS * INTERNAL_SAMPLE_RATE as usize / 1000;
    assert!(
        output_onset >= input_onset + latency_samples,
        "output starts at {output_onset}, speech at {input_onset}: not delayed by the service"
    );
    assert!(rms(&output.samples[output_onset..]) > 0.01);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn input_at_another_rate_is_refused() {
    let dir = scratch_dir("run-rate");
    let input_path = dir.join("in.wav");
    let tone = signals::sine(16_000, 440.0, 0.5, Duration::from_millis(200));
    write_wav(&input_path, 16_000, &tone).expect("input written");

    let status = Command::new(env!("CARGO_BIN_EXE_anyvox-cli"))
        .args(["run", "--input"])
        .arg(&input_path)
        .arg("--output")
        .arg(dir.join("out.wav"))
        .args(["--languages", "fr:en"])
        .status()
        .expect("cli started");
    assert!(!status.success());
    assert!(!dir.join("out.wav").exists());

    let _ = std::fs::remove_dir_all(&dir);
}
