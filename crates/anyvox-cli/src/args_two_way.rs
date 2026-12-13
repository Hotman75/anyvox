//! Options of `two-way`: the microphone played from a file, the call
//! played from a file or captured from a real application, what goes to
//! the call and what the user hears saved to files.

use std::path::PathBuf;
use std::time::Duration;

use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::languages::LanguagePair;

use super::{
    ArgsError, DEFAULT_TAIL, Target, error, parse_languages, parse_number, parse_scope,
    parse_target,
};

/// Where the other party's voice comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallInput {
    /// A WAV file played as the call application.
    File(PathBuf),
    /// A real application playing sound, captured by process (identifier
    /// or name as shown by `apps`).
    App(String),
}

/// Options of `two-way`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwoWayArgs {
    /// WAV file played as the microphone.
    pub mic: PathBuf,
    /// The call application.
    pub call: CallInput,
    /// Where to save what goes to the call.
    pub sent: PathBuf,
    /// Where to save what the user hears.
    pub heard: PathBuf,
    /// Languages of the user and of the other party.
    pub languages: LanguagePair,
    /// Time kept running after the longer input ends.
    pub tail: Duration,
    /// Latency injected by the fake server.
    pub latency: Option<Duration>,
    /// Where what goes to the call is played and recorded.
    pub target: Target,
    /// Where to write the measurements, if asked.
    pub metrics_json: Option<PathBuf>,
    /// Which directions are translated (default both).
    pub scope: CallScope,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<TwoWayArgs, ArgsError> {
    let mut mic = None;
    let mut call = None;
    let mut call_app = None;
    let mut target = Target::File;
    let mut metrics_json = None;
    let mut sent = None;
    let mut heard = None;
    let mut languages = None;
    let mut tail = DEFAULT_TAIL;
    let mut latency = None;
    let mut scope = CallScope::Both;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| error(format!("missing value after {flag}")))
        };
        match flag.as_str() {
            "--mic" => mic = Some(PathBuf::from(value()?)),
            "--call" => call = Some(PathBuf::from(value()?)),
            "--call-app" => call_app = Some(value()?),
            "--scope" => scope = parse_scope(&value()?)?,
            "--to" => target = parse_target(&value()?)?,
            "--metrics-json" => metrics_json = Some(PathBuf::from(value()?)),
            "--sent" => sent = Some(PathBuf::from(value()?)),
            "--heard" => heard = Some(PathBuf::from(value()?)),
            "--languages" => languages = Some(parse_languages(&value()?)?),
            "--tail-secs" => tail = Duration::from_secs(parse_number(&flag, &value()?)?),
            "--latency-ms" => {
                latency = Some(Duration::from_millis(parse_number(&flag, &value()?)?));
            }
            _ => return Err(error(format!("unknown option: {flag}"))),
        }
    }
    let call = match (call, call_app) {
        (Some(file), None) => CallInput::File(file),
        (None, Some(app)) => CallInput::App(app),
        (Some(_), Some(_)) => return Err(error("give --call or --call-app, not both")),
        (None, None) => return Err(error("--call or --call-app is required")),
    };
    Ok(TwoWayArgs {
        mic: mic.ok_or_else(|| error("--mic is required"))?,
        call,
        sent: sent.ok_or_else(|| error("--sent is required"))?,
        heard: heard.ok_or_else(|| error("--heard is required"))?,
        languages: languages.ok_or_else(|| error("--languages is required"))?,
        tail,
        latency,
        target,
        metrics_json,
        scope,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::{Command, parse};

    fn parse_str(line: &str) -> Result<Command, ArgsError> {
        parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn parses_two_way() {
        let Ok(Command::TwoWay(two_way)) = parse_str(
            "two-way --mic m.wav --call c.wav --sent s.wav --heard h.wav --languages fr:en",
        ) else {
            panic!("two-way expected");
        };
        assert_eq!(two_way.mic, PathBuf::from("m.wav"));
        assert_eq!(two_way.call, CallInput::File(PathBuf::from("c.wav")));
        assert_eq!(two_way.sent, PathBuf::from("s.wav"));
        assert_eq!(two_way.heard, PathBuf::from("h.wav"));
        assert_eq!(two_way.languages.mine.as_str(), "fr");
        assert_eq!(two_way.tail, DEFAULT_TAIL);
        assert_eq!(two_way.latency, None);
        assert_eq!(two_way.target, Target::File);
        assert_eq!(two_way.metrics_json, None);

        let Ok(Command::TwoWay(two_way)) = parse_str(
            "two-way --mic m.wav --call c.wav --sent s.wav --heard h.wav --languages fr:en --tail-secs 1 --latency-ms 200",
        ) else {
            panic!("two-way expected");
        };
        assert_eq!(two_way.tail, Duration::from_secs(1));
        assert_eq!(two_way.latency, Some(Duration::from_millis(200)));

        assert!(
            parse_str("two-way --mic m.wav --sent s.wav --heard h.wav --languages fr:en").is_err()
        );
        assert!(parse_str("two-way --mic m.wav --call c.wav --sent s.wav --heard h.wav").is_err());
        assert!(
            parse_str("two-way --mic m.wav --call c.wav --sent s.wav --heard h.wav --languages fr:en --to x")
                .is_err()
        );
    }

    #[test]
    fn parses_the_scope() {
        let line = "two-way --mic m.wav --call c.wav --sent s.wav --heard h.wav --languages fr:en";
        let scope = |extra: &str| match parse_str(&format!("{line}{extra}")) {
            Ok(Command::TwoWay(two_way)) => two_way.scope,
            other => panic!("two-way expected: {other:?}"),
        };
        assert_eq!(scope(""), CallScope::Both);
        assert_eq!(scope(" --scope both"), CallScope::Both);
        assert_eq!(scope(" --scope mine"), CallScope::Mine);
        assert_eq!(scope(" --scope theirs"), CallScope::Other);
        assert!(parse_str(&format!("{line} --scope other")).is_err());
        assert!(parse_str(&format!("{line} --scope")).is_err());
    }

    #[test]
    fn parses_a_real_call_application_and_the_cable() {
        let Ok(Command::TwoWay(two_way)) = parse_str(
            "two-way --mic m.wav --call-app player --sent s.wav --heard h.wav --languages fr:en --to cable --metrics-json m.json",
        ) else {
            panic!("two-way expected");
        };
        assert_eq!(two_way.call, CallInput::App("player".to_owned()));
        assert_eq!(two_way.target, Target::Cable);
        assert_eq!(two_way.metrics_json, Some(PathBuf::from("m.json")));
        assert!(
            parse_str("two-way --mic m.wav --call c.wav --call-app p --sent s.wav --heard h.wav --languages fr:en")
                .is_err()
        );
    }
}
