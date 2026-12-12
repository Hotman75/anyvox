//! Recordings of the real service shipped with the crate (see
//! `fixtures/README.md`): sizes, timing and close codes only, no content.

use crate::scenario::Recording;

/// A short translation, then a normal `1000` close.
pub const NORMAL_WAV: &str = include_str!("../fixtures/normal-wav.jsonl");
/// `1007` for an invalid key, before `setupComplete`.
pub const INVALID_KEY: &str = include_str!("../fixtures/invalid-key.jsonl");
/// `1007` after a second `setup` message.
pub const SECOND_SETUP: &str = include_str!("../fixtures/second-setup.jsonl");
/// `goAway`, then `1008` 50 s later (the middle hour is cut).
pub const GOAWAY: &str = include_str!("../fixtures/goaway.jsonl");

/// Every fixture with its name.
pub const ALL: [(&str, &str); 4] = [
    ("normal-wav", NORMAL_WAV),
    ("invalid-key", INVALID_KEY),
    ("second-setup", SECOND_SETUP),
    ("goaway", GOAWAY),
];

/// Loads a fixture. Shipped fixtures always load; this panics otherwise.
pub fn load(text: &str) -> Recording {
    match Recording::from_jsonl(text) {
        Ok(recording) => recording,
        Err(error) => panic!("invalid fixture: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::RecordedKind;

    #[test]
    fn every_fixture_loads_and_ends_with_a_close() {
        for (name, text) in ALL {
            let recording = load(text);
            assert!(
                matches!(
                    recording.frames.last().map(|f| &f.kind),
                    Some(RecordedKind::Close { .. })
                ),
                "{name}"
            );
        }
    }

    #[test]
    fn fixtures_hold_no_content() {
        for (name, text) in ALL {
            assert!(!text.contains("AIza"), "{name}");
            for line in text.lines() {
                let value: serde_json::Value = serde_json::from_str(line).unwrap();
                check(&value, None, name);
            }
        }
    }

    fn check(value: &serde_json::Value, key: Option<&str>, name: &str) {
        match value {
            serde_json::Value::Object(map) => {
                for (k, v) in map {
                    check(v, Some(k), name);
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| check(v, key, name)),
            serde_json::Value::String(text) => match key {
                Some("data") => assert!(text.ends_with(" bytes>"), "{name}"),
                Some("text") => assert!(text.ends_with(" chars>"), "{name}"),
                Some("newHandle") => assert_eq!(text, "<handle>", "{name}"),
                _ => {}
            },
            _ => {}
        }
    }
}
