//! Sound trace batch for the curves: per 20 ms window, what was heard, what
//! was really sent to the service and the translation played, as levels
//! (bytes, 0 for -60 dBFS or less, 255 for 0 dBFS), and the holes in the
//! translation. No audio, only levels.

use anyvox_core::api::envelope::EnvelopeBatch;
use anyvox_core::config::direction::Direction;
use serde::Serialize;

use crate::dto::state::DirectionDto;

/// Consecutive windows of one direction, from `first_seq`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvelopeBatchDto {
    /// Number of the first window (engine time / 20 ms).
    pub first_seq: u64,
    /// Heard, before any choice.
    pub captured: Vec<u8>,
    /// Sent to the service (zero if nothing went out).
    pub sent: Vec<u8>,
    /// Translation played.
    pub played: Vec<u8>,
    /// Hole in the translation (the playback buffer ran dry inside a reply).
    pub gap: Vec<bool>,
}

impl From<EnvelopeBatch> for EnvelopeBatchDto {
    fn from(batch: EnvelopeBatch) -> Self {
        Self {
            first_seq: batch.first_seq,
            captured: batch.captured,
            sent: batch.sent,
            played: batch.played,
            gap: batch.gap,
        }
    }
}

/// A batch and the direction it traces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectionEnvelopeDto {
    /// Direction traced.
    pub direction: DirectionDto,
    /// Its windows.
    pub batch: EnvelopeBatchDto,
}

impl DirectionEnvelopeDto {
    /// The batch `batch` of `direction`.
    pub fn new(direction: Direction, batch: EnvelopeBatch) -> Self {
        Self {
            direction: direction.into(),
            batch: batch.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_the_interface_reads_it() {
        let dto = DirectionEnvelopeDto::new(
            Direction::Inbound,
            EnvelopeBatch {
                first_seq: 7,
                captured: vec![255, 0],
                sent: vec![128, 0],
                played: vec![0, 64],
                gap: vec![false, true],
            },
        );
        let json = serde_json::to_value(&dto).expect("serializes");
        assert_eq!(
            json,
            serde_json::json!({
                "direction": "inbound",
                "batch": {
                    "firstSeq": 7,
                    "captured": [255, 0],
                    "sent": [128, 0],
                    "played": [0, 64],
                    "gap": [false, true],
                },
            })
        );
    }
}
