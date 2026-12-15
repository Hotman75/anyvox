//! Options of `check-model`.

use super::{ArgsError, error};

/// Options of `check-model`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckModelArgs {
    /// Model asked for, as sent to the service; the client's when `None`.
    pub model: Option<String>,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<CheckModelArgs, ArgsError> {
    match (args.next().as_deref(), args.next(), args.next()) {
        (None, ..) => Ok(CheckModelArgs { model: None }),
        (Some("--model"), Some(model), None) => Ok(CheckModelArgs { model: Some(model) }),
        _ => Err(error("usage: check-model [--model <models/name>]")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(line: &str) -> Result<CheckModelArgs, ArgsError> {
        parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn the_model_is_optional() {
        assert_eq!(parse_str("").unwrap().model, None);
        assert_eq!(
            parse_str("--model models/x").unwrap().model.as_deref(),
            Some("models/x")
        );
        assert!(parse_str("--model").is_err());
        assert!(parse_str("models/x").is_err());
        assert!(parse_str("--model a b").is_err());
    }
}
