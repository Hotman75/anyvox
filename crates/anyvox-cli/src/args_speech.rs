//! Options of `speech`.

use std::path::PathBuf;
use std::time::Duration;

use super::{ArgsError, error, parse_number};

/// Sentence lengths written by `speech`, by default (a short answer, a
/// medium and a long sentence).
pub(super) const DEFAULT_SENTENCES: [Duration; 3] = [
    Duration::from_millis(600),
    Duration::from_secs(2),
    Duration::from_secs(4),
];
/// Silence between sentences written by `speech`, by default.
pub(super) const DEFAULT_GAP: Duration = Duration::from_secs(3);
/// Silence before the first sentence written by `speech`, by default.
pub(super) const DEFAULT_LEAD: Duration = Duration::from_secs(1);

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

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<SpeechArgs, ArgsError> {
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
