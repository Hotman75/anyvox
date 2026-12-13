//! Parsing of the values shared by several commands.

use anyvox_core::config::languages::{LanguageCode, LanguagePair};

use super::ArgsError;

pub(super) fn error(message: impl Into<String>) -> ArgsError {
    ArgsError::new(message)
}

pub(super) fn parse_languages(value: &str) -> Result<LanguagePair, ArgsError> {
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

pub(super) fn parse_number(flag: &str, value: &str) -> Result<u64, ArgsError> {
    value
        .parse()
        .map_err(|_| error(format!("invalid number after {flag}: {value}")))
}
