//! Command-line parsing (no dependency: a handful of options).

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use anyvox_core::config::languages::{LanguageCode, LanguagePair};

/// Translation kept playing after the input file ends, by default.
const DEFAULT_TAIL: Duration = Duration::from_secs(4);

/// Usage text.
pub const USAGE: &str = "\
Usage:
  anyvox-cli devices
      List audio endpoints and the virtual cable status.

  anyvox-cli run --input <in.wav> --output <out.wav> --languages <mine>:<theirs>
                 [--to file|cable] [--tail-secs <n>] [--latency-ms <n>]
      Play a mono or stereo 48 kHz WAV file as the microphone, translate it
      through a local fake Gemini server (never the real service), and save
      what the call would hear into <out.wav>.
        --to file    (default) record the engine output directly.
        --to cable   play into the virtual cable and record its recording end.
        --tail-secs  keep running after the input ends (default 4).
        --latency-ms latency injected by the fake server (default none).

Example with the virtual cable installed:
  anyvox-cli run --input speech.wav --output heard.wav --languages fr:en --to cable
";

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
}

/// A parsed command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Print the usage.
    Help,
    /// List devices.
    Devices,
    /// Translate a file.
    Run(RunArgs),
}

/// Why the command line was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArgsError(String);

impl fmt::Display for ArgsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ArgsError {}

fn error(message: impl Into<String>) -> ArgsError {
    ArgsError(message.into())
}

/// Parses the arguments after the program name.
pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Command, ArgsError> {
    match args.next().as_deref() {
        None | Some("help" | "--help" | "-h") => Ok(Command::Help),
        Some("devices") => match args.next() {
            None => Ok(Command::Devices),
            Some(extra) => Err(error(format!("unexpected argument: {extra}"))),
        },
        Some("run") => parse_run(args).map(Command::Run),
        Some(other) => Err(error(format!("unknown command: {other}"))),
    }
}

fn parse_run(mut args: impl Iterator<Item = String>) -> Result<RunArgs, ArgsError> {
    let mut input = None;
    let mut output = None;
    let mut languages = None;
    let mut target = Target::File;
    let mut tail = DEFAULT_TAIL;
    let mut latency = None;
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
    })
}

fn parse_languages(value: &str) -> Result<LanguagePair, ArgsError> {
    let invalid = || {
        error(format!(
            "invalid languages, expected <mine>:<theirs>: {value}"
        ))
    };
    let (mine, theirs) = value.split_once(':').ok_or_else(invalid)?;
    Ok(LanguagePair {
        mine: LanguageCode::new(mine).ok_or_else(invalid)?,
        theirs: LanguageCode::new(theirs).ok_or_else(invalid)?,
    })
}

fn parse_target(value: &str) -> Result<Target, ArgsError> {
    match value {
        "file" => Ok(Target::File),
        "cable" => Ok(Target::Cable),
        _ => Err(error(format!(
            "invalid --to, expected file or cable: {value}"
        ))),
    }
}

fn parse_number(flag: &str, value: &str) -> Result<u64, ArgsError> {
    value
        .parse()
        .map_err(|_| error(format!("invalid number after {flag}: {value}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(line: &str) -> Result<Command, ArgsError> {
        parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn parses_run_with_every_option() {
        let Ok(Command::Run(run)) = parse_str(
            "run --input a.wav --output b.wav --languages fr:en --to cable --tail-secs 2 --latency-ms 300",
        ) else {
            panic!("run expected");
        };
        assert_eq!(run.input, PathBuf::from("a.wav"));
        assert_eq!(run.output, PathBuf::from("b.wav"));
        assert_eq!(run.languages.mine.as_str(), "fr");
        assert_eq!(run.languages.theirs.as_str(), "en");
        assert_eq!(run.target, Target::Cable);
        assert_eq!(run.tail, Duration::from_secs(2));
        assert_eq!(run.latency, Some(Duration::from_millis(300)));
    }

    #[test]
    fn run_defaults_to_the_file_target() {
        let Ok(Command::Run(run)) = parse_str("run --input a.wav --output b.wav --languages fr:en")
        else {
            panic!("run expected");
        };
        assert_eq!(run.target, Target::File);
        assert_eq!(run.tail, DEFAULT_TAIL);
        assert_eq!(run.latency, None);
    }

    #[test]
    fn refuses_bad_command_lines() {
        assert_eq!(parse_str("").ok(), Some(Command::Help));
        assert_eq!(parse_str("devices").ok(), Some(Command::Devices));
        assert!(parse_str("unknown").is_err());
        assert!(parse_str("run --input a.wav").is_err());
        assert!(parse_str("run --input a.wav --output b.wav --languages fren").is_err());
        assert!(parse_str("run --input a.wav --output b.wav --languages fr:en --to x").is_err());
        assert!(parse_str("run --input").is_err());
    }
}
