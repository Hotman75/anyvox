//! Parsing of the values shared by several commands.

use anyvox_core::config::call_scope::CallScope;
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

/// `both`, `mine` or `theirs` (the engine's "other" party).
pub(super) fn parse_scope(value: &str) -> Result<CallScope, ArgsError> {
    match value {
        "both" => Ok(CallScope::Both),
        "mine" => Ok(CallScope::Mine),
        "theirs" => Ok(CallScope::Other),
        _ => Err(error(format!(
            "invalid --scope, expected both, mine or theirs: {value}"
        ))),
    }
}
