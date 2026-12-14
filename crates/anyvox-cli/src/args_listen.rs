//! Options of `listen`: a real application translated into the user's
//! language, its own sound lowered while the translation plays, what the
//! user hears saved to a file.

use std::path::PathBuf;
use std::time::Duration;

use anyvox_core::config::languages::LanguagePair;

use super::{ArgsError, error, parse_languages, parse_number};

/// Listening length, by default.
const DEFAULT_LISTEN: Duration = Duration::from_secs(20);

/// Options of `listen`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListenArgs {
    /// The listened application (identifier or name as shown by `apps`).
    pub app: String,
    /// Where to save what the user hears.
    pub heard: PathBuf,
    /// Languages of the user and of the application's sound.
    pub languages: LanguagePair,
    /// Time listened once translation is on.
    pub length: Duration,
    /// Level of the original while the translation plays, in percent
    /// (the engine's default when absent).
    pub listen_volume: Option<u8>,
    /// Latency injected by the fake server.
    pub latency: Option<Duration>,
    /// Where to write the measurements, if asked.
    pub metrics_json: Option<PathBuf>,
    /// The WAV file the application plays, for the loudness comparison.
    pub reference: Option<PathBuf>,
    /// Stop listening while the application is lowered, instead of after
    /// `length`.
    pub stop_while_lowered: bool,
    /// Folder of the volume journal file (in memory when absent): what a
    /// killed run left lowered is set back at the next start or by
    /// `restore-volumes`.
    pub journal: Option<PathBuf>,
    /// Translate with the real service and the free key of the credential
    /// vault instead of the fake server.
    pub free_key: bool,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<ListenArgs, ArgsError> {
    let mut app = None;
    let mut heard = None;
    let mut languages = None;
    let mut length = DEFAULT_LISTEN;
    let mut listen_volume = None;
    let mut latency = None;
    let mut metrics_json = None;
    let mut reference = None;
    let mut stop_while_lowered = false;
    let mut journal = None;
    let mut free_key = false;
    while let Some(flag) = args.next() {
        if flag == "--stop-while-lowered" {
            stop_while_lowered = true;
            continue;
        }
        if flag == "--free-key" {
            free_key = true;
            continue;
        }
        let mut value = || {
            args.next()
                .ok_or_else(|| error(format!("missing value after {flag}")))
        };
        match flag.as_str() {
            "--app" => app = Some(value()?),
            "--heard" => heard = Some(PathBuf::from(value()?)),
            "--languages" => languages = Some(parse_languages(&value()?)?),
            "--secs" => length = Duration::from_secs(parse_number(&flag, &value()?)?),
            "--listen-volume" => {
                let percent = parse_number(&flag, &value()?)?;
                listen_volume = Some(
                    u8::try_from(percent)
                        .ok()
                        .filter(|p| *p <= 100)
                        .ok_or_else(|| error("--listen-volume is a percentage (0 to 100)"))?,
                );
            }
            "--latency-ms" => {
                latency = Some(Duration::from_millis(parse_number(&flag, &value()?)?));
            }
            "--metrics-json" => metrics_json = Some(PathBuf::from(value()?)),
            "--reference" => reference = Some(PathBuf::from(value()?)),
            "--journal" => journal = Some(PathBuf::from(value()?)),
            _ => return Err(error(format!("unknown option: {flag}"))),
        }
    }
    if free_key && latency.is_some() {
        return Err(error(
            "--latency-ms applies to the fake server, not to --free-key",
        ));
    }
    Ok(ListenArgs {
        app: app.ok_or_else(|| error("--app is required"))?,
        heard: heard.ok_or_else(|| error("--heard is required"))?,
        languages: languages.ok_or_else(|| error("--languages is required"))?,
        length,
        listen_volume,
        latency,
        metrics_json,
        reference,
        stop_while_lowered,
        journal,
        free_key,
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
    fn parses_listen() {
        let Ok(Command::Listen(listen)) =
            parse_str("listen --app player --heard h.wav --languages fr:en")
        else {
            panic!("listen expected");
        };
        assert_eq!(listen.app, "player");
        assert_eq!(listen.heard, PathBuf::from("h.wav"));
        assert_eq!(listen.length, DEFAULT_LISTEN);
        assert_eq!(listen.listen_volume, None);
        assert!(!listen.stop_while_lowered);
        assert_eq!(listen.journal, None);

        let Ok(Command::Listen(listen)) = parse_str(
            "listen --app p --heard h.wav --languages fr:en --secs 30 --listen-volume 40 \
             --latency-ms 300 --metrics-json m.json --reference r.wav --stop-while-lowered --journal j",
        ) else {
            panic!("listen expected");
        };
        assert_eq!(listen.length, Duration::from_secs(30));
        assert_eq!(listen.listen_volume, Some(40));
        assert_eq!(listen.latency, Some(Duration::from_millis(300)));
        assert_eq!(listen.metrics_json, Some(PathBuf::from("m.json")));
        assert_eq!(listen.reference, Some(PathBuf::from("r.wav")));
        assert!(listen.stop_while_lowered);
        assert_eq!(listen.journal, Some(PathBuf::from("j")));
        assert!(!listen.free_key);

        let Ok(Command::Listen(listen)) =
            parse_str("listen --app p --heard h.wav --languages fr:en --free-key")
        else {
            panic!("listen expected");
        };
        assert!(listen.free_key);
        assert!(
            parse_str("listen --app p --heard h.wav --languages fr:en --free-key --latency-ms 9")
                .is_err()
        );

        assert!(parse_str("listen --heard h.wav --languages fr:en").is_err());
        assert!(
            parse_str("listen --app p --heard h.wav --languages fr:en --listen-volume 101")
                .is_err()
        );
    }
}
