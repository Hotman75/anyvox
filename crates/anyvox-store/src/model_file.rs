//! Format of the model file (`data/model.json`, its published copy and its
//! cache), and its strict reading.
//!
//! `schema` is a major version, as in
//! [`language_catalog_file`](crate::language_catalog_file): additive fields
//! keep it, any other change raises it.

use anyvox_core::config::iso_date::is_iso_date;
use serde::Deserialize;

/// Schema read by this module.
const SCHEMA_VERSION: u32 = 1;

/// Largest file read. The current file is under 1 KiB.
pub const MAX_FILE_BYTES: usize = 16 * 1024;

/// Start of every model name.
const NAME_PREFIX: &str = "models/";

/// Longest model name accepted, prefix included.
const MAX_NAME_LEN: usize = 100;

/// Why a model file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelFileError {
    /// Larger than [`MAX_FILE_BYTES`].
    TooLarge,
    /// Not JSON, or a field missing or of the wrong type.
    Malformed,
    /// Another schema version.
    UnsupportedSchema,
    /// The date is not `YYYY-MM-DD`.
    InvalidDate,
    /// The name is not `models/` then lower-case letters, digits, `.`, `-`.
    InvalidName,
}

/// The model to ask for, and since when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedModel {
    name: String,
    retrieved: String,
}

impl PublishedModel {
    /// Name sent to the service (`models/…`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Date of the file (`YYYY-MM-DD`).
    pub fn retrieved(&self) -> &str {
        &self.retrieved
    }

    /// Whether this file is dated after `other`.
    pub fn is_newer_than(&self, other: &Self) -> bool {
        self.retrieved > other.retrieved
    }
}

/// Fields read from the file, version 1. `source` and `note` are for
/// readers of the file and are not kept.
#[derive(Debug, Deserialize)]
struct ModelFileV1 {
    retrieved: String,
    model: String,
}

/// Only the schema, read first so another version is told apart from a
/// malformed file.
#[derive(Debug, Deserialize)]
struct SchemaOnly {
    schema: u32,
}

/// Reads and checks a model file.
pub fn parse(bytes: &[u8]) -> Result<PublishedModel, ModelFileError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(ModelFileError::TooLarge);
    }
    let schema: SchemaOnly =
        serde_json::from_slice(bytes).map_err(|_| ModelFileError::Malformed)?;
    if schema.schema != SCHEMA_VERSION {
        return Err(ModelFileError::UnsupportedSchema);
    }
    let file: ModelFileV1 = serde_json::from_slice(bytes).map_err(|_| ModelFileError::Malformed)?;
    if !is_iso_date(&file.retrieved) {
        return Err(ModelFileError::InvalidDate);
    }
    if !is_model_name(&file.model) {
        return Err(ModelFileError::InvalidName);
    }
    Ok(PublishedModel {
        name: file.model,
        retrieved: file.retrieved,
    })
}

fn is_model_name(name: &str) -> bool {
    name.len() <= MAX_NAME_LEN
        && name.strip_prefix(NAME_PREFIX).is_some_and(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(retrieved: &str, model: &str) -> Vec<u8> {
        format!(r#"{{"schema":1,"retrieved":"{retrieved}","model":"{model}","later":1}}"#)
            .into_bytes()
    }

    #[test]
    fn the_shipped_data_file_is_valid() {
        assert!(parse(include_bytes!("../../../data/model.json")).is_ok());
    }

    #[test]
    fn reads_the_name_and_the_date() {
        let model = parse(&document("2027-01-03", "models/new-1.5")).unwrap();
        assert_eq!(model.name(), "models/new-1.5");
        assert_eq!(model.retrieved(), "2027-01-03");
        let older = parse(&document("2026-12-31", "models/old")).unwrap();
        assert!(model.is_newer_than(&older));
        assert!(!older.is_newer_than(&model));
        assert!(!model.is_newer_than(&model));
    }

    #[test]
    fn refuses_anything_else() {
        let long = format!("models/{}", "a".repeat(MAX_NAME_LEN));
        for name in [
            "",
            "gemini",
            "models/",
            "models/a b",
            "models/../x",
            "models/A",
            &long,
        ] {
            assert_eq!(
                parse(&document("2027-01-03", name)),
                Err(ModelFileError::InvalidName),
                "{name}"
            );
        }
        assert_eq!(
            parse(&document("yesterday", "models/a")),
            Err(ModelFileError::InvalidDate)
        );
        assert_eq!(
            parse(br#"{"schema":2,"retrieved":"2027-01-03","model":"models/a"}"#),
            Err(ModelFileError::UnsupportedSchema)
        );
        assert_eq!(
            parse(br#"{"schema":1,"retrieved":"2027-01-03"}"#),
            Err(ModelFileError::Malformed)
        );
        assert_eq!(parse(b"<html>"), Err(ModelFileError::Malformed));
        assert_eq!(
            parse(&vec![b' '; MAX_FILE_BYTES + 1]),
            Err(ModelFileError::TooLarge)
        );
    }
}
