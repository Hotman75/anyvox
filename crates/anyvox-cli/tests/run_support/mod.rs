//! Shared by the `run` tests: input file, command line and summary.

#![allow(dead_code, reason = "shared by several test files")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_testkit::signals;
use anyvox_testkit::wav::write_wav;

/// Latency the fake server adds to its answers.
pub const INJECTED_LATENCY_MS: usize = 300;

/// A fresh directory for one test's files.
pub fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("anyvox-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch directory");
    dir
}

/// Writes 0.5 s of silence, 3 s of speech-like audio and 0.5 s of silence
/// to `path`; returns the samples.
pub fn write_speech(path: &Path) -> Vec<f32> {
    let lead = signals::silence(INTERNAL_SAMPLE_RATE, Duration::from_millis(500));
    let speech = signals::speech_like(INTERNAL_SAMPLE_RATE, Duration::from_secs(3), 7);
    let trail = signals::silence(INTERNAL_SAMPLE_RATE, Duration::from_millis(500));
    let input = signals::concat(&[&lead, &speech, &trail]);
    write_wav(path, INTERNAL_SAMPLE_RATE, &input).expect("input written");
    input
}

/// Runs `anyvox-cli run` from `input` to `output` towards `target`, with a
/// 3 s tail and the injected latency.
pub fn run_cli(input: &Path, output: &Path, target: &str) -> Output {
    let latency = INJECTED_LATENCY_MS.to_string();
    Command::new(env!("CARGO_BIN_EXE_anyvox-cli"))
        .args(["run", "--input"])
        .arg(input)
        .arg("--output")
        .arg(output)
        .args(["--languages", "fr:en", "--to", target, "--tail-secs", "3"])
        .args(["--latency-ms", &latency])
        .output()
        .expect("cli started")
}

/// Panics with the CLI output unless it succeeded; returns its stdout.
pub fn expect_success(run: &Output) -> String {
    let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(
        run.status.success(),
        "cli failed: {}\n{stdout}\n{}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    stdout
}

/// Value printed after `label` in the CLI summary (`label N`).
pub fn reported(stdout: &str, label: &str) -> usize {
    let start = stdout
        .find(label)
        .unwrap_or_else(|| panic!("`{label}` missing from:\n{stdout}"))
        + label.len();
    stdout[start..]
        .trim_start()
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no number after `{label}`"))
}

/// Checks the summary shows speech reaching the fake server and its audio
/// stream ended at least once.
pub fn assert_translated(stdout: &str) {
    assert!(reported(stdout, "sessions") >= 1, "{stdout}");
    assert!(reported(stdout, "audio messages") > 0, "{stdout}");
    assert!(reported(stdout, "stream ends") >= 1, "{stdout}");
}
