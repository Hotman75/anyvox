//! Translates what the user types, from their language into the other
//! person's, whether translation is on or off. Nothing is kept, and no text
//! is ever logged.

use std::fmt;
use std::sync::Arc;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::usage::TokenUsage;
use anyvox_core::ports::text_translation::{TextTranslation, TypedText};

use crate::dto::typed_translation::TypedTranslationDto;
use crate::error::ShellError;
use crate::shell::Shell;
use crate::spending_cap::cap_spent;

/// Longest text translated, in characters; the field stops there too.
pub const MAX_CHARS: usize = 500;

/// Translates typed texts with the key in use. Cloning shares it.
#[derive(Clone)]
pub struct TypedTexts(Arc<dyn TextTranslation>);

impl TypedTexts {
    /// Texts translated by `translation`.
    pub fn new(translation: Arc<dyn TextTranslation>) -> Self {
        Self(translation)
    }

    /// Translation of `text`. Blocking. Nothing is asked of the service until
    /// the user accepted the consent notice, nor once the month's cap is
    /// spent and stops spending; what it counted joins
    /// the usage accounts, for a refused text too.
    pub fn translate(&self, shell: &Shell, text: &str) -> Result<TypedTranslationDto, ShellError> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > MAX_CHARS {
            return Err(ShellError::InvalidArgument);
        }
        let snapshot = shell.engine().snapshot();
        // Voice translation cannot start before the first-run notice is
        // accepted; a shortcut can bring a text here before it.
        if !snapshot.settings.consent_accepted {
            return Err(ShellError::ConsentMissing);
        }
        let Some(languages) = snapshot.settings.languages.clone() else {
            return Err(ShellError::InvalidArgument);
        };
        if cap_spent(&snapshot) {
            return Ok(TypedTranslationDto::refused(ErrorCode::BudgetReached, None));
        }
        // The key itself is read just after: switched in between, one text at
        // most is accounted for at the other key's price.
        let paid = snapshot.api_keys.active == KeySlot::Paid;
        let answer = self.0.translate(&TypedText {
            text: text.to_owned(),
            from: languages.mine,
            into: languages.theirs,
        });
        let (tokens, answer) = match answer {
            Ok(translated) => (
                translated.tokens,
                TypedTranslationDto::Translated {
                    text: translated.text,
                },
            ),
            Err(refusal) => (
                refusal.tokens,
                TypedTranslationDto::refused(refusal.code, refusal.retry_after),
            ),
        };
        if tokens != TokenUsage::default() {
            // The engine stopped: the application is quitting, and the
            // translation is still worth showing.
            let _ = shell.send(EngineCommand::AddTextUsage { tokens, paid });
        }
        Ok(answer)
    }
}

impl fmt::Debug for TypedTexts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TypedTexts").finish_non_exhaustive()
    }
}
