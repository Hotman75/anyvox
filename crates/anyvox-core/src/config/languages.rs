//! Language identifiers. The list of supported languages is data, not code.

use std::fmt;

use crate::config::bcp47;

/// Well-formed BCP-47 language code (for example `fr` or `pt-BR`), kept as
/// given.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LanguageCode(String);

impl LanguageCode {
    /// Wraps a code; returns `None` if it is not a well-formed BCP-47 tag
    /// (in particular if it is empty or contains whitespace).
    pub fn new(code: impl Into<String>) -> Option<Self> {
        let code = code.into();
        bcp47::is_well_formed(&code).then_some(Self(code))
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

    #[test]
    fn rejects_malformed_tags() {
        for code in ["<b>", "f", "fr-", "-fr", "fr_FR", "123", "fr-toolongsubtag"] {
            assert!(LanguageCode::new(code).is_none(), "{code}");
        }
        for code in ["fr", "zh-Hans", "sr-Latn-RS", "es-419"] {
            assert_eq!(LanguageCode::new(code).unwrap().as_str(), code);
        }
    }
}
