//! Audio levels for the meters, emitted at 30 Hz at most.

/// Peak levels of one direction, linear in `[0.0, 1.0]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DirectionLevels {
    /// Level of the original audio entering the direction.
    pub input_peak: f32,
    /// Level of the audio the direction plays out.
    pub output_peak: f32,
}

/// Levels of both directions at one instant.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LevelsFrame {
    /// Outbound direction.
    pub outbound: DirectionLevels,
    /// Inbound direction.
    pub inbound: DirectionLevels,
}
