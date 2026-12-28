//! Port translating a short text the user typed, outside any translation
//! session.

use std::fmt;
use std::time::Duration;

use crate::config::languages::LanguageCode;
use crate::error::ErrorCode;
use crate::metrics::usage::TokenUsage;

/// A word or a sentence to translate. `Debug` never shows the text.
#[derive(Clone, PartialEq, Eq)]
pub struct TypedText {
    /// What the user typed.
    pub text: String,
    /// Language it is typed in.
    pub from: LanguageCode,
    /// Language to translate it into.
    pub into: LanguageCode,
}

impl fmt::Debug for TypedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TypedText")
            .field("chars", &self.text.chars().count())
            .field("from", &self.from)
            .field("into", &self.into)
            .finish()
    }
}

/// The translation of a [`TypedText`]. `Debug` never shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct TranslatedText {
    /// The translation, never blank.
    pub text: String,
    /// Tokens the service counted.
    pub tokens: TokenUsage,
}

impl fmt::Debug for TranslatedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TranslatedText")
            .field("chars", &self.text.chars().count())
            .field("tokens", &self.tokens)
            .finish()
    }
}

/// Why a text was not translated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextRefusal {
    /// The cause.
    pub code: ErrorCode,
    /// How long the service asks to wait before the next request, when it
    /// says so.
    pub retry_after: Option<Duration>,
    /// Tokens the service counted all the same.
    pub tokens: TokenUsage,
}

impl From<ErrorCode> for TextRefusal {
    fn from(code: ErrorCode) -> Self {
        Self {
            code,
            retry_after: None,
            tokens: TokenUsage::default(),
        }
    }
}

/// Translates short texts.
///
/// The call goes over the network, uses the stored API key and consumes
/// part of its quota. It blocks: never call it from an audio thread.
pub trait TextTranslation: Send + Sync {
    /// Translation of `typed`. A text the service will not translate yields
    /// [`ErrorCode::TextRefused`].
    fn translate(&self, typed: &TypedText) -> Result<TranslatedText, TextRefusal>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_no_text() {
        let typed = TypedText {
            text: "secret".into(),
            from: LanguageCode::new("fr").unwrap(),
            into: LanguageCode::new("en").unwrap(),
        };
        let translated = TranslatedText {
            text: "secret".into(),
            tokens: TokenUsage::default(),
        };
        for shown in [format!("{typed:?}"), format!("{translated:?}")] {
            assert!(!shown.contains("secret"), "{shown}");
            assert!(shown.contains('6'), "{shown}");
        }
    }
}
