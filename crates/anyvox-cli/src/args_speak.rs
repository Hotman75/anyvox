//! Options of `speak`: the microphone (or a WAV file played as the
//! microphone) translated, to the cable, to a device or to a WAV file.

use std::path::PathBuf;
use std::time::Duration;

use anyvox_core::config::languages::LanguagePair;
use anyvox_core::config::speak::SpeakPlayback;

use super::{ArgsError, DEFAULT_TAIL, error, parse_languages, parse_number};

/// Where `speak` sends the translation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeakTarget {
    /// The virtual cable's playback end.
    Cable,
    /// A playback device, by the identifier `devices` shows.
    Device(String),
    /// Kept in memory, saved as this WAV file when translation stops (never
    /// over an existing file: a numbered name is taken instead).
    File(PathBuf),
}

/// Options of `speak`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeakArgs {
    /// WAV file played as the microphone; `None` uses the real microphone.
    pub input: Option<PathBuf>,
    /// Languages of the user and of the audience.
    pub languages: LanguagePair,
    /// Where the translation goes.
    pub target: SpeakTarget,
    /// How the translation plays on a device.
    pub playback: SpeakPlayback,
    /// Microphone closed while the translation plays on a device.
    pub echo_guard: bool,
    /// Time kept running after the input file ends.
    pub tail: Duration,
    /// Running length with the real microphone (`None`: until Enter).
    pub secs: Option<Duration>,
    /// Latency injected by the fake server.
    pub latency: Option<Duration>,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<SpeakArgs, ArgsError> {
    let mut input = None;
    let mut languages = None;
    let mut target = None;
    let mut playback = SpeakPlayback::Continuous;
    let mut echo_guard = true;
    let mut tail = DEFAULT_TAIL;
    let mut secs = None;
    let mut latency = None;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| error(format!("missing value after {flag}")))
        };
        match flag.as_str() {
            "--input" => input = Some(PathBuf::from(value()?)),
            "--languages" => languages = Some(parse_languages(&value()?)?),
            "--to" => target = Some(parse_speak_target(&value()?)?),
            "--playback" => playback = parse_playback(&value()?)?,
            "--echo-guard" => echo_guard = parse_switch(&flag, &value()?)?,
            "--tail-secs" => tail = Duration::from_secs(parse_number(&flag, &value()?)?),
            "--secs" => secs = Some(Duration::from_secs(parse_number(&flag, &value()?)?)),
            "--latency-ms" => {
                latency = Some(Duration::from_millis(parse_number(&flag, &value()?)?));
            }
            _ => return Err(error(format!("unknown option: {flag}"))),
        }
    }
    if input.is_some() && secs.is_some() {
        return Err(error("--secs only applies to the real microphone"));
    }
    Ok(SpeakArgs {
        input,
        languages: languages.ok_or_else(|| error("--languages is required"))?,
        target: target.ok_or_else(|| error("--to is required"))?,
        playback,
        echo_guard,
        tail,
        secs,
        latency,
    })
}

fn parse_speak_target(value: &str) -> Result<SpeakTarget, ArgsError> {
    let invalid = || error("invalid --to, expected cable, device:<id> or file:<path.wav>");
    match value.split_once(':') {
        None if value == "cable" => Ok(SpeakTarget::Cable),
        Some(("device", id)) if !id.is_empty() => Ok(SpeakTarget::Device(id.to_owned())),
        Some(("file", path)) if !path.is_empty() => Ok(SpeakTarget::File(PathBuf::from(path))),
        _ => Err(invalid()),
    }
}

fn parse_playback(value: &str) -> Result<SpeakPlayback, ArgsError> {
    match value {
        "continuous" => Ok(SpeakPlayback::Continuous),
        "sentence" => Ok(SpeakPlayback::BySentence),
        _ => Err(error(format!(
            "invalid --playback, expected continuous or sentence: {value}"
        ))),
    }
}

fn parse_switch(flag: &str, value: &str) -> Result<bool, ArgsError> {
    match value {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(error(format!(
            "invalid value after {flag}, expected on or off: {value}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::{Command, parse};

    fn parse_str(line: &str) -> Result<Command, ArgsError> {
        parse(line.split_whitespace().map(str::to_owned))
    }

    fn speak(line: &str) -> SpeakArgs {
        match parse_str(line) {
            Ok(Command::Speak(args)) => args,
            other => panic!("speak expected: {other:?}"),
        }
    }

    #[test]
    fn parses_speak_with_its_defaults() {
        let args = speak("speak --input in.wav --languages fr:en --to file:out.wav");
        assert_eq!(args.input, Some(PathBuf::from("in.wav")));
        assert_eq!(args.languages.theirs.as_str(), "en");
        assert_eq!(args.target, SpeakTarget::File(PathBuf::from("out.wav")));
        assert_eq!(args.playback, SpeakPlayback::Continuous);
        assert!(args.echo_guard);
        assert_eq!(args.tail, DEFAULT_TAIL);
        assert_eq!(args.secs, None);
        assert_eq!(args.latency, None);
    }

    #[test]
    fn parses_every_target_and_option() {
        assert_eq!(
            speak("speak --languages fr:en --to cable").target,
            SpeakTarget::Cable
        );
        let args = speak(
            "speak --languages fr:en --to device:{0.0.0}.abc --playback sentence --echo-guard off --secs 30 --latency-ms 200",
        );
        assert_eq!(args.target, SpeakTarget::Device("{0.0.0}.abc".to_owned()));
        assert_eq!(args.playback, SpeakPlayback::BySentence);
        assert!(!args.echo_guard);
        assert_eq!(args.secs, Some(Duration::from_secs(30)));
        assert_eq!(args.latency, Some(Duration::from_millis(200)));
        // A drive letter after `file:` stays part of the path.
        assert_eq!(
            speak("speak --languages fr:en --to file:C:\\out.wav").target,
            SpeakTarget::File(PathBuf::from("C:\\out.wav"))
        );
    }

    #[test]
    fn refuses_bad_speak_lines() {
        assert!(parse_str("speak --languages fr:en").is_err());
        assert!(parse_str("speak --to cable").is_err());
        for target in ["x", "device:", "file:", "file", "device", "cable:1"] {
            assert!(
                parse_str(&format!("speak --languages fr:en --to {target}")).is_err(),
                "{target}"
            );
        }
        assert!(parse_str("speak --languages fr:en --to cable --playback x").is_err());
        assert!(parse_str("speak --languages fr:en --to cable --echo-guard maybe").is_err());
        assert!(parse_str("speak --languages fr:en --to cable --echo-guard").is_err());
        assert!(parse_str("speak --input a.wav --languages fr:en --to cable --secs 5").is_err());
        assert!(parse_str("speak --languages fr:en --to cable --bogus 1").is_err());
    }
}
