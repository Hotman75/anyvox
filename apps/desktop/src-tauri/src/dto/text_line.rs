//! A line of the on-screen text, as sent to the interface. Its words are
//! private: `Debug` hides them, so they cannot reach a log.

use std::fmt;

use anyvox_core::text::transcript::TranscriptLine;
use serde::Serialize;

use crate::dto::state::DirectionDto;

/// A sentence or so of one direction, sent again whole as it grows.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextLineDto {
    /// Grows with each new line; the same while a line grows.
    pub id: u64,
    /// Who speaks: `inbound` for the others, `outbound` for the user.
    pub direction: DirectionDto,
    /// The translation.
    pub translated: String,
    /// The words as spoken (the user's own only; else empty).
    pub spoken: String,
}

impl From<&TranscriptLine> for TextLineDto {
    fn from(line: &TranscriptLine) -> Self {
        Self {
            id: line.id,
            direction: line.direction.into(),
            translated: line.translated.clone(),
            spoken: line.spoken.clone(),
        }
    }
}

impl fmt::Debug for TextLineDto {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextLineDto")
            .field("id", &self.id)
            .field("direction", &self.direction)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn line() -> TextLineDto {
        TextLineDto {
            id: 3,
            direction: DirectionDto::Outbound,
            translated: "Hello".to_owned(),
            spoken: "Bonjour".to_owned(),
        }
    }

    #[test]
    fn the_shape_is_stable() {
        assert_eq!(
            serde_json::to_value(line()).unwrap(),
            json!({"id": 3, "direction": "outbound", "translated": "Hello", "spoken": "Bonjour"})
        );
    }

    #[test]
    fn debug_hides_the_words() {
        let shown = format!("{:?}", line());
        assert!(!shown.contains("Hello") && !shown.contains("Bonjour"));
    }
}
