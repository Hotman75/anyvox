//! Format of the price file (`data/pricing.json`), its strict reading, and
//! the copy embedded at build time.
//!
//! `schema` is a major version, as in [`model_file`](crate::model_file):
//! additive fields keep it, any other change raises it.

use anyvox_core::config::iso_date::is_iso_date;
use anyvox_core::config::pricing::PriceList;
use anyvox_core::metrics::cost::UsdMicros;
use serde::Deserialize;

/// Schema read by this module.
const SCHEMA_VERSION: u32 = 1;

/// Largest file read. The current file is under 1 KiB.
pub const MAX_FILE_BYTES: usize = 16 * 1024;

/// Highest price accepted, in dollars per million tokens: above, it is a
/// mistake of unit.
const MAX_PRICE: f64 = 10_000.0;

/// File shipped with the program.
const EMBEDDED: &[u8] = include_bytes!("../../../data/pricing.json");

/// Why a price file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricingFileError {
    /// Larger than [`MAX_FILE_BYTES`].
    TooLarge,
    /// Not JSON, or a field missing or of the wrong type.
    Malformed,
    /// Another schema version.
    UnsupportedSchema,
    /// The date is not `YYYY-MM-DD`.
    InvalidDate,
    /// A price is negative or beyond reason.
    InvalidPrice,
    /// The free tier's limit is zero.
    InvalidLimit,
}

/// Fields read from the file, version 1. `source` and `note` are for
/// readers of the file and are not kept.
#[derive(Debug, Deserialize)]
struct PricingFileV1 {
    retrieved: String,
    input_audio_usd_per_million_tokens: f64,
    output_audio_usd_per_million_tokens: f64,
    input_text_usd_per_million_tokens: f64,
    output_text_usd_per_million_tokens: f64,
    free_tier: FreeTierV1,
}

#[derive(Debug, Deserialize)]
struct FreeTierV1 {
    input_tokens_per_minute: u64,
}

/// Only the schema, read first so another version is told apart from a
/// malformed file.
#[derive(Debug, Deserialize)]
struct SchemaOnly {
    schema: u32,
}

/// Prices shipped with the program.
pub fn embedded() -> Result<PriceList, PricingFileError> {
    parse(EMBEDDED)
}

/// Reads and checks a price file.
pub fn parse(bytes: &[u8]) -> Result<PriceList, PricingFileError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(PricingFileError::TooLarge);
    }
    let schema: SchemaOnly =
        serde_json::from_slice(bytes).map_err(|_| PricingFileError::Malformed)?;
    if schema.schema != SCHEMA_VERSION {
        return Err(PricingFileError::UnsupportedSchema);
    }
    let file: PricingFileV1 =
        serde_json::from_slice(bytes).map_err(|_| PricingFileError::Malformed)?;
    if !is_iso_date(&file.retrieved) {
        return Err(PricingFileError::InvalidDate);
    }
    if file.free_tier.input_tokens_per_minute == 0 {
        return Err(PricingFileError::InvalidLimit);
    }
    Ok(PriceList {
        retrieved: file.retrieved,
        input_per_million: price(file.input_audio_usd_per_million_tokens)?,
        output_per_million: price(file.output_audio_usd_per_million_tokens)?,
        text_input_per_million: price(file.input_text_usd_per_million_tokens)?,
        text_output_per_million: price(file.output_text_usd_per_million_tokens)?,
        free_input_tokens_per_minute: file.free_tier.input_tokens_per_minute,
    })
}

/// Dollars to micro-dollars, rounded.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // range checked
fn price(dollars: f64) -> Result<UsdMicros, PricingFileError> {
    if !(0.0..=MAX_PRICE).contains(&dollars) {
        return Err(PricingFileError::InvalidPrice);
    }
    Ok(UsdMicros((dollars * 1_000_000.0).round() as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(retrieved: &str, input: &str, limit: &str) -> Vec<u8> {
        format!(
            r#"{{"schema":1,"retrieved":"{retrieved}","later":1,
            "input_audio_usd_per_million_tokens":{input},
            "output_audio_usd_per_million_tokens":21.0,
            "input_text_usd_per_million_tokens":0.3,
            "output_text_usd_per_million_tokens":2.5,
            "free_tier":{{"input_tokens_per_minute":{limit}}}}}"#
        )
        .into_bytes()
    }

    #[test]
    fn the_shipped_data_file_is_valid() {
        let prices = embedded().unwrap();
        assert!(prices.input_per_million > UsdMicros::ZERO);
        assert!(prices.output_per_million > UsdMicros::ZERO);
        assert!(prices.text_input_per_million > UsdMicros::ZERO);
        assert!(prices.text_output_per_million > UsdMicros::ZERO);
    }

    #[test]
    fn reads_prices_in_micro_dollars() {
        assert_eq!(
            parse(&document("2027-01-03", "3.5", "20000")),
            Ok(PriceList {
                retrieved: "2027-01-03".into(),
                input_per_million: UsdMicros(3_500_000),
                output_per_million: UsdMicros(21_000_000),
                text_input_per_million: UsdMicros(300_000),
                text_output_per_million: UsdMicros(2_500_000),
                free_input_tokens_per_minute: 20_000,
            })
        );
    }

    #[test]
    fn refuses_anything_else() {
        let cases = [
            (
                document("yesterday", "3.5", "1"),
                PricingFileError::InvalidDate,
            ),
            (
                document("2027-01-03", "-1", "1"),
                PricingFileError::InvalidPrice,
            ),
            (
                document("2027-01-03", "3500000", "1"),
                PricingFileError::InvalidPrice,
            ),
            (
                document("2027-01-03", "\"3.5\"", "1"),
                PricingFileError::Malformed,
            ),
            (
                document("2027-01-03", "3.5", "0"),
                PricingFileError::InvalidLimit,
            ),
            (
                br#"{"schema":2}"#.to_vec(),
                PricingFileError::UnsupportedSchema,
            ),
            (br#"{"schema":1}"#.to_vec(), PricingFileError::Malformed),
            (b"<html>".to_vec(), PricingFileError::Malformed),
            (vec![b' '; MAX_FILE_BYTES + 1], PricingFileError::TooLarge),
        ];
        for (bytes, error) in cases {
            assert_eq!(parse(&bytes), Err(error));
        }
    }
}
