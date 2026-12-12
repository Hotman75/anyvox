//! `anyvox-cli run --to cable`: a WAV file goes through the engine and the
//! local fake server into the installed virtual cable, whose recording end
//! is saved. Needs VB-Cable; ignored by default: run with
//! `cargo test -p anyvox-cli --test run_cable_vm -- --ignored --nocapture`.

mod run_support;

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_testkit::assert_audio::{assert_finite, rms};
use anyvox_testkit::onset::first_onset;
use anyvox_testkit::wav::read_wav;
use run_support::{
    INJECTED_LATENCY_MS, assert_translated, expect_success, run_cli, scratch_dir, write_speech,
};

const ONSET_THRESHOLD: f32 = 0.05;

#[test]
#[ignore = "needs VB-Cable installed"]
fn file_is_translated_into_the_virtual_cable() {
    let dir = scratch_dir("run-cable");
    let input_path = dir.join("in.wav");
    let output_path = dir.join("heard.wav");
    let input = write_speech(&input_path);

    let stdout = expect_success(&run_cli(&input_path, &output_path, "cable"));
    // Counts and durations only (see the CLI's report).
    #[allow(clippy::print_stderr)]
    {
        eprintln!("{stdout}");
    }
    assert_translated(&stdout);

    let heard = read_wav(&output_path).expect("output written");
    assert_eq!(heard.sample_rate, INTERNAL_SAMPLE_RATE);
    assert_finite(&heard.samples);
    // The cable is recorded from before the file starts, so the answer comes
    // at least the injected latency after the speech in the file.
    let input_onset = first_onset(&input, ONSET_THRESHOLD).expect("input has speech");
    let heard_onset = first_onset(&heard.samples, ONSET_THRESHOLD).expect("cable has sound");
    let latency_samples = INJECTED_LATENCY_MS * INTERNAL_SAMPLE_RATE as usize / 1000;
    assert!(
        heard_onset >= input_onset + latency_samples,
        "cable sound at {heard_onset}, speech at {input_onset}: not delayed by the service"
    );
    assert!(rms(&heard.samples[heard_onset..]) > 0.01);

    let _ = std::fs::remove_dir_all(&dir);
}
