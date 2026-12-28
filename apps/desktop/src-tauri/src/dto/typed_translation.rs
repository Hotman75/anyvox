//! Answer to a typed text.

use std::fmt;
use std::time::Duration;

use anyvox_core::error::ErrorCode;
use serde::Serialize;

/// The translation, or why there is none. `Debug` never shows the text.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TypedTranslationDto {
    /// The translation.
    Translated {
        /// What to show.
        text: String,
    },
    /// Not translated.
    Refused {
        /// Error code, as the commands' own errors.
        code: &'static str,
        /// How long the service asks to wait, in milliseconds.
        retry_after_ms: Option<u64>,
    },
}

impl TypedTranslationDto {
    /// A refusal for `code`.
    pub fn refused(code: ErrorCode, retry_after: Option<Duration>) -> Self {
        Self::Refused {
            code: code.as_str(),
            retry_after_ms: retry_after
                .map(|wait| u64::try_from(wait.as_millis()).unwrap_or(u64::MAX)),
        }
    }
}

impl fmt::Debug for TypedTranslationDto {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Translated { text } => f
                .debug_struct("Translated")
                .field("chars", &text.chars().count())
                .finish(),
            Self::Refused {
                code,
                retry_after_ms,
            } => f
                .debug_struct("Refused")
                .field("code", code)
                .field("retry_after_ms", retry_after_ms)
                .finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_for_the_interface_and_hides_the_text_from_logs() {
        let translated = TypedTranslationDto::Translated {
            text: "secret".into(),
        };
        assert_eq!(
            serde_json::to_value(&translated).unwrap(),
            json!({ "status": "translated", "text": "secret" })
        );
        assert!(!format!("{translated:?}").contains("secret"));
        let wait = Some(Duration::from_millis(41_900));
        assert_eq!(
            serde_json::to_value(TypedTranslationDto::refused(ErrorCode::QuotaExceeded, wait))
                .unwrap(),
            json!({ "status": "refused", "code": "quota_exceeded", "retryAfterMs": 41_900 })
        );
    }
}
