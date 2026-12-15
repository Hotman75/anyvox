//! Checks the values the interface sends and turns them into core types.
//! Anything malformed is refused with [`ShellError::InvalidArgument`].

use anyvox_core::config::currency::CurrencyCode;
use anyvox_core::config::favorite_languages::MAX_FAVORITE_LANGUAGES;
use anyvox_core::config::favorite_voices::MAX_FAVORITE_VOICES;
use anyvox_core::config::languages::{LanguageCode, LanguagePair};
use anyvox_core::config::shortcut::Shortcut;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};

use crate::dto::settings::{LanguagePairDto, VoiceDto};
use crate::error::ShellError;

/// A language code.
pub fn language(code: String) -> Result<LanguageCode, ShellError> {
    LanguageCode::new(code).ok_or(ShellError::InvalidArgument)
}

/// A language pair.
pub fn languages(pair: LanguagePairDto) -> Result<LanguagePair, ShellError> {
    Ok(LanguagePair {
        mine: language(pair.mine)?,
        theirs: language(pair.theirs)?,
    })
}

/// A list of favourite languages: every code well formed, and not more
/// than the list keeps (repeats are dropped by the engine).
pub fn favorite_languages(codes: Vec<String>) -> Result<Vec<LanguageCode>, ShellError> {
    if codes.len() > MAX_FAVORITE_LANGUAGES {
        return Err(ShellError::InvalidArgument);
    }
    codes.into_iter().map(language).collect()
}

/// A list of favourite voices: every name filled in, and not more than the
/// list keeps (repeats are dropped by the engine).
pub fn favorite_voices(names: Vec<String>) -> Result<Vec<VoiceName>, ShellError> {
    if names.len() > MAX_FAVORITE_VOICES {
        return Err(ShellError::InvalidArgument);
    }
    names.into_iter().map(voice_name).collect()
}

/// A voice choice.
pub fn voice(voice: VoiceDto) -> Result<VoiceChoice, ShellError> {
    match voice {
        VoiceDto::Reproduced => Ok(VoiceChoice::Reproduced),
        VoiceDto::Prebuilt { name } => voice_name(name).map(VoiceChoice::Prebuilt),
    }
}

/// The name of a voice.
fn voice_name(name: String) -> Result<VoiceName, ShellError> {
    VoiceName::new(name).ok_or(ShellError::InvalidArgument)
}

/// A keyboard shortcut, only its length checked.
pub fn shortcut(keys: &str) -> Result<Shortcut, ShellError> {
    Shortcut::new(keys).ok_or(ShellError::InvalidArgument)
}

/// A currency code.
pub fn currency(code: &str) -> Result<CurrencyCode, ShellError> {
    CurrencyCode::new(code).ok_or(ShellError::InvalidArgument)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_malformed_values() {
        let bad_pair = LanguagePairDto {
            mine: "fr".to_owned(),
            theirs: "pt BR".to_owned(),
        };
        assert_eq!(languages(bad_pair), Err(ShellError::InvalidArgument));
        let blank = VoiceDto::Prebuilt {
            name: " ".to_owned(),
        };
        assert_eq!(voice(blank), Err(ShellError::InvalidArgument));
        assert_eq!(shortcut(" "), Err(ShellError::InvalidArgument));
        assert_eq!(currency("EURO"), Err(ShellError::InvalidArgument));
        assert_eq!(
            favorite_languages(vec!["fr".to_owned(), "pt BR".to_owned()]),
            Err(ShellError::InvalidArgument)
        );
        let too_many = vec!["fr".to_owned(); MAX_FAVORITE_LANGUAGES + 1];
        assert_eq!(
            favorite_languages(too_many),
            Err(ShellError::InvalidArgument)
        );
        assert_eq!(
            favorite_voices(vec!["Kore".to_owned(), " ".to_owned()]),
            Err(ShellError::InvalidArgument)
        );
        let too_many = vec!["Kore".to_owned(); MAX_FAVORITE_VOICES + 1];
        assert_eq!(favorite_voices(too_many), Err(ShellError::InvalidArgument));
    }

    #[test]
    fn accepts_valid_values() {
        let pair = LanguagePairDto {
            mine: "fr".to_owned(),
            theirs: "en".to_owned(),
        };
        assert_eq!(languages(pair).unwrap().theirs.as_str(), "en");
        assert_eq!(currency("eur").unwrap().as_str(), "EUR");
        let favorites = favorite_languages(vec!["pt-BR".to_owned(), "fr".to_owned()]).unwrap();
        assert_eq!(favorites[0].as_str(), "pt-BR");
        assert!(favorite_languages(Vec::new()).unwrap().is_empty());
        let favorites = favorite_voices(vec!["Puck".to_owned(), "Kore".to_owned()]).unwrap();
        assert_eq!(favorites[0].as_str(), "Puck");
        assert!(favorite_voices(Vec::new()).unwrap().is_empty());
    }
}
