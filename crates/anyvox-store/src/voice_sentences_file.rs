//! Format of the voice-preview sentences (`data/voice-preview.json`), its
//! strict reading, and the copy embedded at build time.
//!
//! `schema` is a major version, as in [`pricing_file`](crate::pricing_file):
//! additive fields keep it, any other change raises it.

use std::collections::BTreeMap;

use anyvox_core::config::iso_date::is_iso_date;
use serde::Deserialize;

/// Schema read by this module.
const SCHEMA_VERSION: u32 = 1;

/// Largest file read. The current file is under 4 KiB.
pub const MAX_FILE_BYTES: usize = 64 * 1024;

/// Longest sentence accepted, in characters: each one is paid for.
const MAX_SENTENCE_CHARS: usize = 120;

/// Language used when the requested one has no sentence.
const FALLBACK: &str = "en";

/// File shipped with the program.
const EMBEDDED: &[u8] = include_bytes!("../../../data/voice-preview.json");

/// Why a sentence file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceSentencesError {
    /// Larger than [`MAX_FILE_BYTES`].
    TooLarge,
    /// Not JSON, or a field missing or of the wrong type.
    Malformed,
    /// Another schema version.
    UnsupportedSchema,
    /// The date is not `YYYY-MM-DD`.
    InvalidDate,
    /// A sentence is blank or too long.
    InvalidSentence,
    /// No sentence in the fallback language.
    MissingFallback,
}

/// Fields read from the file, version 1. `note` is for readers of the file
/// and is not kept.
#[derive(Debug, Deserialize)]
struct VoiceSentencesV1 {
    updated: String,
    sentences: BTreeMap<String, String>,
}

/// Only the schema, read first so another version is told apart from a
/// malformed file.
#[derive(Debug, Deserialize)]
struct SchemaOnly {
    schema: u32,
}

/// One sentence per language, with a fallback for the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceSentences {
    by_language: BTreeMap<String, String>,
    fallback: String,
}

impl VoiceSentences {
    /// Sentence for `language` (BCP-47), and the language it is written in:
    /// the language itself, else its base language, else English.
    pub fn pick(&self, language: Option<&str>) -> (&str, &str) {
        let language = language.unwrap_or(FALLBACK);
        let base = language.split('-').next().unwrap_or(language);
        [language, base]
            .into_iter()
            .find_map(|wanted| {
                self.by_language
                    .iter()
                    .find(|(code, _)| code.eq_ignore_ascii_case(wanted))
            })
            .map_or((FALLBACK, &self.fallback), |(code, sentence)| {
                (code, sentence)
            })
    }
}

/// Sentences shipped with the program.
pub fn embedded() -> Result<VoiceSentences, VoiceSentencesError> {
    parse(EMBEDDED)
}

/// Reads and checks a sentence file.
pub fn parse(bytes: &[u8]) -> Result<VoiceSentences, VoiceSentencesError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(VoiceSentencesError::TooLarge);
    }
    let schema: SchemaOnly =
        serde_json::from_slice(bytes).map_err(|_| VoiceSentencesError::Malformed)?;
    if schema.schema != SCHEMA_VERSION {
        return Err(VoiceSentencesError::UnsupportedSchema);
    }
    let file: VoiceSentencesV1 =
        serde_json::from_slice(bytes).map_err(|_| VoiceSentencesError::Malformed)?;
    if !is_iso_date(&file.updated) {
        return Err(VoiceSentencesError::InvalidDate);
    }
    let valid = |sentence: &String| {
        !sentence.trim().is_empty() && sentence.chars().count() <= MAX_SENTENCE_CHARS
    };
    if !file.sentences.values().all(valid) {
        return Err(VoiceSentencesError::InvalidSentence);
    }
    let fallback = file
        .sentences
        .get(FALLBACK)
        .cloned()
        .ok_or(VoiceSentencesError::MissingFallback)?;
    Ok(VoiceSentences {
        by_language: file.sentences,
        fallback,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language_catalog_file;

    fn document(updated: &str, sentences: &str) -> Vec<u8> {
        format!(r#"{{"schema":1,"updated":"{updated}","later":1,"sentences":{sentences}}}"#)
            .into_bytes()
    }

    #[test]
    fn the_shipped_file_is_valid_and_names_known_languages_only() {
        let sentences = embedded().unwrap();
        let catalog =
            language_catalog_file::parse(include_bytes!("../../../data/languages.json")).unwrap();
        for code in sentences.by_language.keys() {
            let known = catalog.languages().iter().any(|l| l.as_str() == code);
            assert!(known, "{code}");
        }
    }

    #[test]
    fn picks_the_language_then_its_base_then_english() {
        let sentences = parse(&document(
            "2027-01-03",
            r#"{"en":"Hello","fr":"Salut","pt-BR":"Oi"}"#,
        ))
        .unwrap();
        assert_eq!(sentences.pick(Some("fr")), ("fr", "Salut"));
        assert_eq!(sentences.pick(Some("fr-CA")), ("fr", "Salut"));
        assert_eq!(sentences.pick(Some("pt-br")), ("pt-BR", "Oi"));
        assert_eq!(sentences.pick(Some("sw")), ("en", "Hello"));
        assert_eq!(sentences.pick(None), ("en", "Hello"));
    }

    #[test]
    fn refuses_anything_else() {
        let long = format!(r#"{{"en":"{}"}}"#, "a".repeat(MAX_SENTENCE_CHARS + 1));
        let cases = [
            (
                document("yesterday", r#"{"en":"a"}"#),
                VoiceSentencesError::InvalidDate,
            ),
            (
                document("2027-01-03", r#"{"en":" "}"#),
                VoiceSentencesError::InvalidSentence,
            ),
            (
                document("2027-01-03", &long),
                VoiceSentencesError::InvalidSentence,
            ),
            (
                document("2027-01-03", r#"{"fr":"a"}"#),
                VoiceSentencesError::MissingFallback,
            ),
            (document("2027-01-03", "[]"), VoiceSentencesError::Malformed),
            (
                br#"{"schema":2}"#.to_vec(),
                VoiceSentencesError::UnsupportedSchema,
            ),
            (
                vec![b' '; MAX_FILE_BYTES + 1],
                VoiceSentencesError::TooLarge,
            ),
        ];
        for (bytes, error) in cases {
            assert_eq!(parse(&bytes), Err(error));
        }
    }
}
