//! Options of `run`.

use std::path::PathBuf;
use std::time::Duration;

use anyvox_core::config::languages::LanguagePair;

use super::{ArgsError, error, parse_languages, parse_number};

/// Translation kept playing after the input file ends, by default.
pub(super) const DEFAULT_TAIL: Duration = Duration::from_secs(4);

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
    /// Time kept running after the input ends.
    pub tail: Duration,
    /// Latency injected by the fake server.
    pub latency: Option<Duration>,
    /// Where to write the measurements, if asked.
    pub metrics_json: Option<PathBuf>,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<RunArgs, ArgsError> {
    let mut input = None;
    let mut output = None;
    let mut languages = None;
    let mut target = Target::File;
    let mut tail = DEFAULT_TAIL;
    let mut latency = None;
    let mut metrics_json = None;
    while let Some(flag) = args.next() {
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
            "--latency-ms" => {
                latency = Some(Duration::from_millis(parse_number(&flag, &value()?)?));
            }
            "--metrics-json" => metrics_json = Some(PathBuf::from(value()?)),
            _ => return Err(error(format!("unknown option: {flag}"))),
        }
    }
    Ok(RunArgs {
        input: input.ok_or_else(|| error("--input is required"))?,
        output: output.ok_or_else(|| error("--output is required"))?,
        languages: languages.ok_or_else(|| error("--languages is required"))?,
        target,
        tail,
        latency,
        metrics_json,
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
