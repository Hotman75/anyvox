//! Command-line parsing (no dependency: a handful of options).

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use anyvox_core::config::languages::{LanguageCode, LanguagePair};

/// Translation kept playing after the input file ends, by default.
const DEFAULT_TAIL: Duration = Duration::from_secs(4);
/// Sentence lengths written by `speech`, by default (a short answer, a
/// medium and a long sentence).
const DEFAULT_SENTENCES: [Duration; 3] = [
    Duration::from_millis(600),
    Duration::from_secs(2),
    Duration::from_secs(4),
];
/// Silence between sentences written by `speech`, by default.
const DEFAULT_GAP: Duration = Duration::from_secs(3);
/// Silence before the first sentence written by `speech`, by default.
const DEFAULT_LEAD: Duration = Duration::from_secs(1);
/// Length of an application recording by `capture-app`, by default.
const DEFAULT_CAPTURE_SECS: u64 = 10;

/// Usage text.
pub const USAGE: &str = "\
Usage:
  anyvox-cli devices
      List audio endpoints and the virtual cable status.

  anyvox-cli apps
      List the applications that have an audio session (playing ones
      first), with their stable identifier, and whether per-application
      capture works on this system.

  anyvox-cli capture-app --app <id or name> --output <out.wav> [--secs <n>]
      Record one application (and the processes it starts) into a mono
      48 kHz WAV file, following it if it restarts.
        --app   identifier or name shown by `apps` (name: case-insensitive).
        --secs  recording length (default 10).

  anyvox-cli run --input <in.wav> --output <out.wav> --languages <mine>:<theirs>
                 [--to file|cable] [--tail-secs <n>] [--latency-ms <n>]
                 [--metrics-json <metrics.json>]
      Play a mono or stereo 48 kHz WAV file as the microphone, translate it
      through a local fake Gemini server (never the real service), and save
      what the call would hear into <out.wav>.
        --to file    (default) record the engine output directly.
        --to cable   play into the virtual cable and record its recording end.
        --tail-secs  keep running after the input ends (default 4).
        --latency-ms latency injected by the fake server (default none).
        --metrics-json  write the measurements (per-sentence latencies,
                     completeness, sessions, errors) to this JSON file.

  anyvox-cli speech --output <speech.wav> [--sentences <s,s,...>]
                    [--gap-ms <n>] [--seed <n>] [--lead-ms <n>]
      Write synthetic speech-like sentences (no real voice) at 48 kHz, mono:
      a lead silence, then each sentence followed by the gap.
        --sentences  sentence lengths in seconds (default 0.6,2,4).
        --gap-ms     silence after each sentence (default 3000).
        --seed       random seed of the syllables (default 1).
        --lead-ms    silence before the first sentence (default 1000).

  anyvox-cli two-way --mic <mine.wav> (--call <theirs.wav> | --call-app <id or name>)
                     --sent <sent.wav> --heard <heard.wav> --languages <mine>:<theirs>
                     [--to file|cable] [--tail-secs <n>] [--latency-ms <n>]
                     [--metrics-json <metrics.json>]
      Play one mono or stereo 48 kHz WAV file as the microphone and another
      as the call application (or capture a real application playing sound),
      translate both directions through a local fake Gemini server (never
      the real service), and save what the call would hear into <sent.wav>
      and what the user would hear into <heard.wav>. With files only and
      --to file, no device is used.
        --call-app   application captured by process, as shown by `apps`
                     (waited for up to 15 s).
        --to file    (default) record what goes to the call directly.
        --to cable   play it into the virtual cable and record its
                     recording end.
        --tail-secs  keep running after the longer input ends (default 4;
                     with --call-app, after the microphone file ends).
        --latency-ms latency injected by the fake server (default none).
        --metrics-json  write the measurements of both directions (latency,
                     completeness, cross-talk, sessions, errors) to this file.

  anyvox-cli listen --app <id or name> --heard <heard.wav> --languages <mine>:<theirs>
                    [--secs <n>] [--listen-volume <percent>] [--latency-ms <n>]
                    [--metrics-json <metrics.json>] [--reference <played.wav>]
                    [--stop-while-lowered] [--journal <folder>]
      Translate a real application playing sound in the \"listen\" mode
      through a local fake Gemini server (never the real service): the
      application is lowered while the translation plays and set back
      afterwards. What the user would hear is saved into <heard.wav>.
        --app        application captured by process, as shown by `apps`
                     (waited for up to 15 s).
        --secs       listening length once translation is on (default 20).
        --listen-volume  level of the original while the translation plays
                     (default the engine's).
        --latency-ms latency injected by the fake server (default none).
        --metrics-json  write the measurements (the application's level over
                     time, its level after stopping and quitting, loudness
                     of what was heard) to this file.
        --reference  the WAV file the application plays, to compare
                     loudness with.
        --stop-while-lowered  stop as soon as the application is lowered
                     (after 3 s at least), to check it is set back.
        --journal    keep the volume journal in this folder (default in
                     memory): a level a killed run left lowered is set back
                     at the next start, or by `restore-volumes`.

  anyvox-cli restore-volumes --journal <folder>
      Set the applications a killed `listen` left lowered back to their own
      level, from its journal folder. Fails while one has no audio session.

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
    /// Where to write the measurements, if asked.
    pub metrics_json: Option<PathBuf>,
}

#[path = "args_two_way.rs"]
mod two_way;

pub use two_way::{CallInput, TwoWayArgs};

#[path = "args_listen.rs"]
mod listen;

pub use listen::ListenArgs;

/// Options of `speech`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeechArgs {
    /// Output WAV file.
    pub output: PathBuf,
    /// Length of each sentence.
    pub sentences: Vec<Duration>,
    /// Silence after each sentence.
    pub gap: Duration,
    /// Random seed of the syllables.
    pub seed: u64,
    /// Silence before the first sentence.
    pub lead: Duration,
}

/// Options of `capture-app`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureAppArgs {
    /// Identifier or display name of the application.
    pub app: String,
    /// Output WAV file.
    pub output: PathBuf,
    /// Recording length.
    pub length: Duration,
}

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
    /// Set back what a killed `listen` left lowered.
    RestoreVolumes(PathBuf),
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
        Some("apps") => match args.next() {
            None => Ok(Command::Apps),
            Some(extra) => Err(error(format!("unexpected argument: {extra}"))),
        },
        Some("capture-app") => parse_capture_app(args).map(Command::CaptureApp),
        Some("run") => parse_run(args).map(Command::Run),
        Some("speech") => parse_speech(args).map(Command::Speech),
        Some("two-way") => two_way::parse(args).map(Command::TwoWay),
        Some("listen") => listen::parse(args).map(Command::Listen),
        Some("restore-volumes") => parse_restore_volumes(args).map(Command::RestoreVolumes),
        Some(other) => Err(error(format!("unknown command: {other}"))),
    }
}

fn parse_restore_volumes(mut args: impl Iterator<Item = String>) -> Result<PathBuf, ArgsError> {
    match (args.next().as_deref(), args.next(), args.next()) {
        (Some("--journal"), Some(dir), None) => Ok(PathBuf::from(dir)),
        _ => Err(error("usage: restore-volumes --journal <folder>")),
    }
}

fn parse_run(mut args: impl Iterator<Item = String>) -> Result<RunArgs, ArgsError> {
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

fn parse_speech(mut args: impl Iterator<Item = String>) -> Result<SpeechArgs, ArgsError> {
    let mut output = None;
    let mut sentences = DEFAULT_SENTENCES.to_vec();
    let mut gap = DEFAULT_GAP;
    let mut seed = 1;
    let mut lead = DEFAULT_LEAD;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| error(format!("missing value after {flag}")))
        };
        match flag.as_str() {
            "--output" => output = Some(PathBuf::from(value()?)),
            "--sentences" => sentences = parse_seconds_list(&value()?)?,
            "--gap-ms" => gap = Duration::from_millis(parse_number(&flag, &value()?)?),
            "--seed" => seed = parse_number(&flag, &value()?)?,
            "--lead-ms" => lead = Duration::from_millis(parse_number(&flag, &value()?)?),
            _ => return Err(error(format!("unknown option: {flag}"))),
        }
    }
    Ok(SpeechArgs {
        output: output.ok_or_else(|| error("--output is required"))?,
        sentences,
        gap,
        seed,
        lead,
    })
}

fn parse_capture_app(mut args: impl Iterator<Item = String>) -> Result<CaptureAppArgs, ArgsError> {
    let mut app = None;
    let mut output = None;
    let mut secs = DEFAULT_CAPTURE_SECS;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| error(format!("missing value after {flag}")))
        };
        match flag.as_str() {
            "--app" => app = Some(value()?),
            "--output" => output = Some(PathBuf::from(value()?)),
            "--secs" => secs = parse_number(&flag, &value()?)?,
            _ => return Err(error(format!("unknown option: {flag}"))),
        }
    }
    if secs == 0 {
        return Err(error("--secs must be at least 1"));
    }
    Ok(CaptureAppArgs {
        app: app.ok_or_else(|| error("--app is required"))?,
        output: output.ok_or_else(|| error("--output is required"))?,
        length: Duration::from_secs(secs),
    })
}

/// Longest sentence `speech` accepts, in seconds.
const MAX_SENTENCE_SECS: f64 = 60.0;

fn parse_seconds_list(value: &str) -> Result<Vec<Duration>, ArgsError> {
    let invalid = || {
        error(format!(
            "invalid --sentences, expected seconds between 0 and {MAX_SENTENCE_SECS} separated by commas: {value}"
        ))
    };
    value
        .split(',')
        .map(|item| {
            let seconds: f64 = item.trim().parse().map_err(|_| invalid())?;
            if seconds > 0.0 && seconds <= MAX_SENTENCE_SECS {
                Ok(Duration::from_secs_f64(seconds))
            } else {
                Err(invalid())
            }
        })
        .collect()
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
        assert_eq!(run.metrics_json, None);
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
