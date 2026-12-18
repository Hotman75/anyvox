//! Voices suggested for the people heard (`data/people-voices.json`): its
//! strict reading, and the copy embedded at build time.
//!
//! `schema` is a major version, as in [`model_file`](crate::model_file):
//! additive fields keep it, any other change raises it.

use anyvox_core::config::iso_date::is_iso_date;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};
use anyvox_core::people::MAX_PEOPLE;
use serde::Deserialize;

/// Schema read by this module.
const SCHEMA_VERSION: u32 = 1;

/// File shipped with the program.
const EMBEDDED: &[u8] = include_bytes!("../../../data/people-voices.json");

/// Why the file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeopleVoicesError {
    /// Not JSON, or a field missing or of the wrong type.
    Malformed,
    /// Another schema version.
    UnsupportedSchema,
    /// The date is not `YYYY-MM-DD`.
    InvalidDate,
    /// A name is not one, or is there twice.
    InvalidVoice,
}

/// Fields read from the file, version 1: as many deep voices as high ones.
#[derive(Debug, Deserialize)]
struct PeopleVoicesV1 {
    schema: u32,
    retrieved: String,
    deep: [String; MAX_PEOPLE / 2],
    high: [String; MAX_PEOPLE / 2],
}

/// Voices shipped with the program, deep ones first.
pub fn embedded() -> Result<[VoiceChoice; MAX_PEOPLE], PeopleVoicesError> {
    parse(EMBEDDED)
}

/// Reads and checks a file.
pub fn parse(bytes: &[u8]) -> Result<[VoiceChoice; MAX_PEOPLE], PeopleVoicesError> {
    let file: PeopleVoicesV1 =
        serde_json::from_slice(bytes).map_err(|_| PeopleVoicesError::Malformed)?;
    if file.schema != SCHEMA_VERSION {
        return Err(PeopleVoicesError::UnsupportedSchema);
    }
    if !is_iso_date(&file.retrieved) {
        return Err(PeopleVoicesError::InvalidDate);
    }
    let mut voices: [VoiceChoice; MAX_PEOPLE] = Default::default();
    for (index, name) in file.deep.into_iter().chain(file.high).enumerate() {
        let name = VoiceName::new(name).ok_or(PeopleVoicesError::InvalidVoice)?;
        let voice = VoiceChoice::Prebuilt(name);
        if voices[..index].contains(&voice) {
            return Err(PeopleVoicesError::InvalidVoice);
        }
        voices[index] = voice;
    }
    Ok(voices)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(schema: u32, date: &str, last: &str) -> Vec<u8> {
        format!(
            r#"{{"schema":{schema},"retrieved":"{date}","later":1,
            "deep":["a","b"],"high":["c","{last}"]}}"#
        )
        .into_bytes()
    }

    /// The interface looks them up in the list the API gives, all in lower
    /// case: written otherwise, they would pass for voices taken away.
    #[test]
    fn the_shipped_names_are_written_as_the_api_lists_them() {
        for voice in embedded().unwrap() {
            let VoiceChoice::Prebuilt(name) = voice else {
                panic!("a prebuilt voice");
            };
            assert_eq!(name.as_str(), name.as_str().to_lowercase());
        }
    }

    #[test]
    fn the_shipped_data_file_is_valid() {
        assert!(embedded().is_ok());
    }

    #[test]
    fn deep_voices_come_first() {
        let named = |name: &str| VoiceChoice::Prebuilt(VoiceName::new(name).unwrap());
        assert_eq!(
            parse(&document(1, "2027-01-03", "d")),
            Ok(["a", "b", "c", "d"].map(named))
        );
    }

    #[test]
    fn anything_else_is_refused() {
        use PeopleVoicesError as E;
        for (bytes, error) in [
            (document(2, "2027-01-03", "d"), E::UnsupportedSchema),
            (document(1, "yesterday", "d"), E::InvalidDate),
            (document(1, "2027-01-03", "a"), E::InvalidVoice),
            (document(1, "2027-01-03", " "), E::InvalidVoice),
            (b"{}".to_vec(), E::Malformed),
        ] {
            assert_eq!(parse(&bytes), Err(error));
        }
    }
}
