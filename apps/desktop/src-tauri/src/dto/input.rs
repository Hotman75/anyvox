//! Checks the values the interface sends and turns them into core types.
//! Anything malformed is refused with [`ShellError::InvalidArgument`].

use anyvox_core::config::currency::CurrencyCode;
use anyvox_core::config::languages::{LanguageCode, LanguagePair};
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

/// A voice choice.
pub fn voice(voice: VoiceDto) -> Result<VoiceChoice, ShellError> {
    match voice {
        VoiceDto::Reproduced => Ok(VoiceChoice::Reproduced),
        VoiceDto::Prebuilt { name } => VoiceName::new(name)
            .map(VoiceChoice::Prebuilt)
            .ok_or(ShellError::InvalidArgument),
    }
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
        assert_eq!(currency("EURO"), Err(ShellError::InvalidArgument));
    }

    #[test]
    fn accepts_valid_values() {
        let pair = LanguagePairDto {
            mine: "fr".to_owned(),
            theirs: "en".to_owned(),
        };
        assert_eq!(languages(pair).unwrap().theirs.as_str(), "en");
        assert_eq!(currency("eur").unwrap().as_str(), "EUR");
    }
}
