//! Command-line parsing (no dependency: a handful of options).

use std::fmt;
use std::path::PathBuf;

#[path = "args_usage.rs"]
mod usage;

pub use usage::USAGE;

#[path = "args_values.rs"]
mod values;

use values::{error, parse_languages, parse_number, parse_scope};

#[path = "args_run.rs"]
mod run;

use run::{DEFAULT_TAIL, parse_target};
pub use run::{RunArgs, Target};

#[path = "args_speech.rs"]
mod speech;

pub use speech::SpeechArgs;

#[path = "args_capture_app.rs"]
mod capture_app;

pub use capture_app::CaptureAppArgs;

#[path = "args_two_way.rs"]
mod two_way;

pub use two_way::{CallInput, TwoWayArgs};

#[path = "args_speak.rs"]
mod speak;

pub use speak::{SpeakArgs, SpeakTarget};

#[path = "args_listen.rs"]
mod listen;

pub use listen::ListenArgs;

#[path = "args_word_loss.rs"]
mod word_loss;

pub use word_loss::WordLossArgs;

#[path = "args_check_model.rs"]
mod check_model;

pub use check_model::CheckModelArgs;

/// A parsed command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Print the usage.
    Help,
    /// List devices.
    Devices,
    /// List applications playing audio.
    Apps,
    /// Record one application into a file.
    CaptureApp(CaptureAppArgs),
    /// Translate a file.
    Run(RunArgs),
    /// Write a test speech file.
    Speech(SpeechArgs),
    /// Translate two files, one per direction.
    TwoWay(TwoWayArgs),
    /// Translate a real application in the "listen" mode.
    Listen(ListenArgs),
    /// Translate the voice in the "speak" mode.
    Speak(SpeakArgs),
    /// Set back what a killed `listen` left lowered.
    RestoreVolumes(PathBuf),
    /// Count the words a transcription lost against a reference text.
    WordLoss(WordLossArgs),
    /// Ask the real service whether it accepts a model.
    CheckModel(CheckModelArgs),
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

impl ArgsError {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

/// Parses the arguments after the program name.
pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Command, ArgsError> {
    match args.next().as_deref() {
        None | Some("help" | "--help" | "-h") => Ok(Command::Help),
        Some("devices") => match args.next() {
            None => Ok(Command::Devices),
            Some(extra) => Err(error(format!("unexpected argument: {extra}"))),
        },
        Some("apps") => match args.next() {
            None => Ok(Command::Apps),
            Some(extra) => Err(error(format!("unexpected argument: {extra}"))),
        },
        Some("capture-app") => capture_app::parse(args).map(Command::CaptureApp),
        Some("run") => run::parse(args).map(Command::Run),
        Some("speech") => speech::parse(args).map(Command::Speech),
        Some("two-way") => two_way::parse(args).map(Command::TwoWay),
        Some("speak") => speak::parse(args).map(Command::Speak),
        Some("listen") => listen::parse(args).map(Command::Listen),
        Some("restore-volumes") => parse_restore_volumes(args).map(Command::RestoreVolumes),
        Some("word-loss") => word_loss::parse(args).map(Command::WordLoss),
        Some("check-model") => check_model::parse(args).map(Command::CheckModel),
        Some(other) => Err(error(format!("unknown command: {other}"))),
    }
}

fn parse_restore_volumes(mut args: impl Iterator<Item = String>) -> Result<PathBuf, ArgsError> {
    match (args.next().as_deref(), args.next(), args.next()) {
        (Some("--journal"), Some(dir), None) => Ok(PathBuf::from(dir)),
        _ => Err(error("usage: restore-volumes --journal <folder>")),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use super::capture_app::DEFAULT_CAPTURE_SECS;
    use super::speech::{DEFAULT_GAP, DEFAULT_LEAD, DEFAULT_SENTENCES};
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
        assert_eq!(run.metrics_json, None);
    }

    #[test]
    fn parses_the_tail_limit_and_the_burst_factor() {
        let Ok(Command::Run(run)) = parse_str(
            "run --input a.wav --output b.wav --languages fr:en --max-tail-secs 12 --burst-factor 2",
        ) else {
            panic!("run expected");
        };
        assert_eq!(run.max_tail, Duration::from_secs(12));
        assert_eq!(run.burst_factor, Some(2));
        let Ok(Command::Run(run)) = parse_str("run --input a.wav --output b.wav --languages fr:en")
        else {
            panic!("run expected");
        };
        assert_eq!(run.max_tail, Duration::from_secs(30));
        assert_eq!(run.burst_factor, None);
    }

    #[test]
    fn parses_the_metrics_file() {
        let Ok(Command::Run(run)) =
            parse_str("run --input a.wav --output b.wav --languages fr:en --metrics-json m.json")
        else {
            panic!("run expected");
        };
        assert_eq!(run.metrics_json, Some(PathBuf::from("m.json")));
        assert!(
            parse_str("run --input a.wav --output b.wav --languages fr:en --metrics-json").is_err()
        );
    }

    #[test]
    fn parses_speech() {
        let Ok(Command::Speech(speech)) = parse_str("speech --output s.wav") else {
            panic!("speech expected");
        };
        assert_eq!(speech.output, PathBuf::from("s.wav"));
        assert_eq!(speech.sentences, DEFAULT_SENTENCES.to_vec());
        assert_eq!(speech.gap, DEFAULT_GAP);
        assert_eq!(speech.seed, 1);
        assert_eq!(speech.lead, DEFAULT_LEAD);

        let Ok(Command::Speech(speech)) = parse_str(
            "speech --output s.wav --sentences 0.5,1.5 --gap-ms 2000 --seed 9 --lead-ms 6000",
        ) else {
            panic!("speech expected");
        };
        assert_eq!(
            speech.sentences,
            vec![Duration::from_millis(500), Duration::from_millis(1_500)]
        );
        assert_eq!(speech.gap, Duration::from_secs(2));
        assert_eq!(speech.seed, 9);
        assert_eq!(speech.lead, Duration::from_secs(6));

        assert!(parse_str("speech").is_err());
        assert!(parse_str("speech --output s.wav --sentences 0").is_err());
        assert!(parse_str("speech --output s.wav --sentences 1,x").is_err());
        assert!(parse_str("speech --output s.wav --sentences 61").is_err());
    }

    #[test]
    fn parses_the_application_commands() {
        assert_eq!(parse_str("apps").ok(), Some(Command::Apps));
        assert!(parse_str("apps extra").is_err());

        let Ok(Command::CaptureApp(capture)) = parse_str("capture-app --app player --output a.wav")
        else {
            panic!("capture-app expected");
        };
        assert_eq!(capture.app, "player");
        assert_eq!(capture.output, PathBuf::from("a.wav"));
        assert_eq!(capture.length, Duration::from_secs(DEFAULT_CAPTURE_SECS));

        let Ok(Command::CaptureApp(capture)) =
            parse_str("capture-app --app player --output a.wav --secs 3")
        else {
            panic!("capture-app expected");
        };
        assert_eq!(capture.length, Duration::from_secs(3));

        assert!(parse_str("capture-app --output a.wav").is_err());
        assert!(parse_str("capture-app --app player").is_err());
        assert!(parse_str("capture-app --app player --output a.wav --secs 0").is_err());
        assert!(parse_str("capture-app --app player --output a.wav --secs x").is_err());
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
    fn parses_the_quality_bench_options() {
        let Ok(Command::Run(run)) =
            parse_str("run --input a.wav --output b.wav --languages fr:en --jitter-ms 150")
        else {
            panic!("run expected");
        };
        assert!(!run.free_key);
        assert_eq!(run.jitter, Some(Duration::from_millis(150)));
        let Ok(Command::Run(run)) =
            parse_str("run --input a.wav --output b.wav --languages fr:en --free-key")
        else {
            panic!("run expected");
        };
        assert!(run.free_key);
        // The delays belong to the fake server.
        assert!(
            parse_str(
                "run --input a.wav --output b.wav --languages fr:en --free-key --latency-ms 5"
            )
            .is_err()
        );
        let Ok(Command::WordLoss(loss)) = parse_str("word-loss --reference r.txt --heard h.txt")
        else {
            panic!("word-loss expected");
        };
        assert_eq!(loss.reference, PathBuf::from("r.txt"));
        assert!(parse_str("word-loss --reference r.txt").is_err());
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
