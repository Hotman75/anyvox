//! Audio level frame for the meters.

use anyvox_core::api::levels::{DirectionLevels, LevelsFrame};
use serde::Serialize;

/// Peak levels of one direction, linear in `[0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectionLevelsDto {
    /// Original audio entering the direction.
    pub input_peak: f32,
    /// Audio the direction plays out.
    pub output_peak: f32,
}

impl From<DirectionLevels> for DirectionLevelsDto {
    fn from(levels: DirectionLevels) -> Self {
        Self {
            input_peak: levels.input_peak,
            output_peak: levels.output_peak,
        }
    }
}

/// Levels of both directions at one instant.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelsDto {
    /// Outbound direction.
    pub outbound: DirectionLevelsDto,
    /// Inbound direction.
    pub inbound: DirectionLevelsDto,
}

impl From<LevelsFrame> for LevelsDto {
    fn from(frame: LevelsFrame) -> Self {
        Self {
            outbound: frame.outbound.into(),
            inbound: frame.inbound.into(),
        }
    }
}
