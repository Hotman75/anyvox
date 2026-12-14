//! Options of `run`.

use std::path::PathBuf;
use std::time::Duration;

use anyvox_core::config::languages::LanguagePair;

use super::{ArgsError, error, parse_languages, parse_number};

/// Translation kept playing after the input file ends, by default.
pub(super) const DEFAULT_TAIL: Duration = Duration::from_secs(4);

/// Longest time `run` waits after the input ends for the engine to finish
/// (translation heard to the end), by default.
pub(super) const DEFAULT_MAX_TAIL: Duration = Duration::from_secs(30);

/// Where `run` sends the translation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Recorded in memory, no device involved.
    File,
    /// Played into the virtual cable, recorded from its recording end.
    Cable,
}

/// Options of `run`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunArgs {
    /// Input WAV file.
    pub input: PathBuf,
    /// Output WAV file.
    pub output: PathBuf,
    /// Languages of the user and of the other party.
    pub languages: LanguagePair,
    /// Where the translation goes.
    pub target: Target,
    /// Least time kept running after the input ends.
    pub tail: Duration,
    /// Most time kept running after the input ends: past `tail`, the run
    /// goes on until the engine is at rest and its playback buffer empty,
    /// but never beyond this.
    pub max_tail: Duration,
    /// Fastest pace of the audio held while a session opens, as a multiple
    /// of real time (the engine's default when absent).
    pub burst_factor: Option<u32>,
    /// Latency injected by the fake server.
    pub latency: Option<Duration>,
    /// Where to write the measurements, if asked.
    pub metrics_json: Option<PathBuf>,
    /// Use the real Gemini service with the free key of the credential
    /// vault instead of the fake server.
    pub free_key: bool,
    /// Largest random delay of each block of the fake server's answer.
    pub jitter: Option<Duration>,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<RunArgs, ArgsError> {
    let mut input = None;
    let mut output = None;
    let mut languages = None;
    let mut target = Target::File;
    let mut tail = DEFAULT_TAIL;
    let mut max_tail = DEFAULT_MAX_TAIL;
    let mut burst_factor = None;
    let mut latency = None;
    let mut metrics_json = None;
    let mut free_key = false;
    let mut jitter = None;
    while let Some(flag) = args.next() {
        if flag == "--free-key" {
            free_key = true;
            continue;
        }
        let mut value = || {
            args.next()
                .ok_or_else(|| error(format!("missing value after {flag}")))
        };
        match flag.as_str() {
            "--input" => input = Some(PathBuf::from(value()?)),
            "--output" => output = Some(PathBuf::from(value()?)),
            "--languages" => languages = Some(parse_languages(&value()?)?),
            "--to" => target = parse_target(&value()?)?,
            "--tail-secs" => tail = Duration::from_secs(parse_number(&flag, &value()?)?),
            "--max-tail-secs" => {
                max_tail = Duration::from_secs(parse_number(&flag, &value()?)?);
            }
            "--burst-factor" => {
                let factor: u64 = parse_number(&flag, &value()?)?;
                burst_factor = Some(
                    u32::try_from(factor)
                        .ok()
                        .filter(|factor| *factor > 0)
                        .ok_or_else(|| error(format!("invalid {flag}: {factor}")))?,
                );
            }
            "--latency-ms" => {
                latency = Some(Duration::from_millis(parse_number(&flag, &value()?)?));
            }
            "--jitter-ms" => {
                jitter = Some(Duration::from_millis(parse_number(&flag, &value()?)?));
            }
            "--metrics-json" => metrics_json = Some(PathBuf::from(value()?)),
            _ => return Err(error(format!("unknown option: {flag}"))),
        }
    }
    if free_key && (latency.is_some() || jitter.is_some()) {
        return Err(error(
            "--latency-ms and --jitter-ms apply to the fake server, not to --free-key",
        ));
    }
    Ok(RunArgs {
        input: input.ok_or_else(|| error("--input is required"))?,
        output: output.ok_or_else(|| error("--output is required"))?,
        languages: languages.ok_or_else(|| error("--languages is required"))?,
        target,
        tail,
        max_tail,
        burst_factor,
        latency,
        metrics_json,
        free_key,
        jitter,
    })
}

pub(super) fn parse_target(value: &str) -> Result<Target, ArgsError> {
    match value {
        "file" => Ok(Target::File),
        "cable" => Ok(Target::Cable),
        _ => Err(error(format!(
            "invalid --to, expected file or cable: {value}"
        ))),
    }
}
