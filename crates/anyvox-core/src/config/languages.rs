//! Language identifiers. The list of supported languages is data, not code.

use std::fmt;

/// BCP-47 language code (for example `fr` or `pt-BR`), kept as given.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LanguageCode(String);

impl LanguageCode {
    /// Wraps a code; returns `None` if it is empty or contains whitespace.
    pub fn new(code: impl Into<String>) -> Option<Self> {
        let code = code.into();
        if code.is_empty() || code.chars().any(char::is_whitespace) {
            None
        } else {
            Some(Self(code))
        }
    }

    /// The code as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LanguageCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// "My language ⇄ the other person's language".
///
/// Outbound translates into `theirs`; inbound translates into `mine`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LanguagePair {
    /// Language the user speaks and listens to.
    pub mine: LanguageCode,
    /// Language of the other participants.
    pub theirs: LanguageCode,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_spaces() {
        assert!(LanguageCode::new("").is_none());
        assert!(LanguageCode::new("pt BR").is_none());
        assert_eq!(LanguageCode::new("pt-BR").unwrap().as_str(), "pt-BR");
    }
}
