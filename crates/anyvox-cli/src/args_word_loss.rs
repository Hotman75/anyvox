//! Options of `word-loss`: a reference text and a transcription.

use std::path::PathBuf;

use super::{ArgsError, error};

/// Options of `word-loss`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordLossArgs {
    /// Text of what should have been heard.
    pub reference: PathBuf,
    /// Transcription of what was heard.
    pub heard: PathBuf,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<WordLossArgs, ArgsError> {
    let mut reference = None;
    let mut heard = None;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| error(format!("missing value after {flag}")))
        };
        match flag.as_str() {
            "--reference" => reference = Some(PathBuf::from(value()?)),
            "--heard" => heard = Some(PathBuf::from(value()?)),
            _ => return Err(error(format!("unknown option: {flag}"))),
        }
    }
    Ok(WordLossArgs {
        reference: reference.ok_or_else(|| error("--reference is required"))?,
        heard: heard.ok_or_else(|| error("--heard is required"))?,
    })
}
