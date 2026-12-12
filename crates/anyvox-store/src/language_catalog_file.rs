//! Format of the language catalog file (`data/languages.json`, its
//! published copy and its cache), and its strict reading.
//!
//! `schema` is a major version: additive fields keep it, and are ignored by
//! older readers; any other change raises it, and older readers then keep
//! what they had.

use std::collections::BTreeMap;

use anyvox_core::config::language_catalog::{CatalogError, LanguageCatalog};
use serde::Deserialize;

/// Schema read by this module.
pub const SCHEMA_VERSION: u32 = 1;

/// Largest file read. The current list is under 4 KiB.
pub const MAX_FILE_BYTES: usize = 64 * 1024;

/// Why a catalog file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogFileError {
    /// Larger than [`MAX_FILE_BYTES`].
    TooLarge,
    /// Not JSON, or a field of the wrong type.
    Malformed,
    /// Another schema version.
    UnsupportedSchema,
    /// JSON of the right shape whose content is refused.
    Invalid(CatalogError),
}

/// Fields read from the file, version 1. `source`, `note` and
/// `regionsSource` are for readers of the file and are not kept.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogFileV1 {
    retrieved: String,
    languages: Vec<String>,
    #[serde(default)]
    aliases: BTreeMap<String, String>,
    #[serde(default)]
    regions: BTreeMap<String, String>,
}

/// Only the schema, read first so another version is told apart from a
/// malformed file.
#[derive(Debug, Deserialize)]
struct SchemaOnly {
    schema: u32,
}

/// Reads and checks a catalog file.
pub fn parse(bytes: &[u8]) -> Result<LanguageCatalog, CatalogFileError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(CatalogFileError::TooLarge);
    }
    let schema: SchemaOnly =
        serde_json::from_slice(bytes).map_err(|_| CatalogFileError::Malformed)?;
    if schema.schema != SCHEMA_VERSION {
        return Err(CatalogFileError::UnsupportedSchema);
    }
    let file: CatalogFileV1 =
        serde_json::from_slice(bytes).map_err(|_| CatalogFileError::Malformed)?;
    // Aliases and regions are re-sorted by language order so the result does
    // not depend on the order of the file's keys.
    // Codes compare without case, as in the catalog.
    let order = |code: &str| {
        file.languages
            .iter()
            .position(|l| l.eq_ignore_ascii_case(code))
    };
    let mut regions: Vec<(String, String)> = file.regions.into_iter().collect();
    regions.sort_by_key(|(language, _)| order(language));
    LanguageCatalog::new(
        &file.retrieved,
        file.languages,
        file.aliases.into_iter().collect(),
        regions,
    )
    .map_err(CatalogFileError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The data file shipped with the application.
    const SHIPPED: &[u8] = include_bytes!("../../../data/languages.json");

    #[test]
    fn the_shipped_data_file_is_valid() {
        let catalog = parse(SHIPPED).unwrap();
        assert!(catalog.languages().iter().any(|c| c.as_str() == "fr"));
        assert!(catalog.aliases().iter().any(|(a, _)| a.as_str() == "nb"));
        let regions = catalog.regions();
        assert!(
            regions
                .iter()
                .any(|(l, r)| l.as_str() == "pt-BR" && r == "BR")
        );
        // Every region follows the language order.
        let position = |code: &str| {
            catalog
                .languages()
                .iter()
                .position(|l| l.as_str() == code)
                .unwrap()
        };
        assert!(
            regions
                .windows(2)
                .all(|w| position(w[0].0.as_str()) < position(w[1].0.as_str()))
        );
    }

    #[test]
    fn regions_follow_the_language_order_whatever_their_case() {
        let file = br#"{"schema":1,"retrieved":"2027-01-03","languages":["pt-BR","fr"],
            "regions":{"Fr":"FR","pt-br":"BR"}}"#;
        let catalog = parse(file).unwrap();
        let regions: Vec<_> = catalog
            .regions()
            .iter()
            .map(|(l, r)| (l.as_str(), r.as_str()))
            .collect();
        assert_eq!(regions, [("pt-BR", "BR"), ("fr", "FR")]);
    }

    #[test]
    fn accepts_additive_fields_and_missing_optional_ones() {
        let file =
            br#"{"schema":1,"retrieved":"2027-01-03","languages":["fr","en"],"later":[1,2]}"#;
        let catalog = parse(file).unwrap();
        assert_eq!(catalog.languages().len(), 2);
        assert!(catalog.aliases().is_empty());
        assert!(catalog.regions().is_empty());
    }

    #[test]
    fn refuses_other_schemas_and_garbage() {
        assert_eq!(
            parse(br#"{"schema":2,"retrieved":"2027-01-03","languages":["fr"]}"#),
            Err(CatalogFileError::UnsupportedSchema)
        );
        assert_eq!(
            parse(br#"{"retrieved":"2027-01-03","languages":["fr"]}"#),
            Err(CatalogFileError::Malformed)
        );
        assert_eq!(parse(b"<html>"), Err(CatalogFileError::Malformed));
        assert_eq!(
            parse(br#"{"schema":1,"retrieved":"2027-01-03","languages":"fr"}"#),
            Err(CatalogFileError::Malformed)
        );
        assert_eq!(
            parse(br#"{"schema":1,"retrieved":"2027-01-03","languages":["fr","f r"]}"#),
            Err(CatalogFileError::Invalid(CatalogError::MalformedCode))
        );
        let mut big =
            br#"{"schema":1,"retrieved":"2027-01-03","languages":["fr"],"pad":""#.to_vec();
        big.extend(std::iter::repeat_n(b'a', MAX_FILE_BYTES));
        big.extend(br#""}"#);
        assert_eq!(parse(&big), Err(CatalogFileError::TooLarge));
    }
}
