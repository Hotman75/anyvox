//! Separation of two people speaking at once, as the interface sees it.

use anyvox_core::api::separation::{SeparationFallback, SeparationSnapshot, SeparationState};
use serde::Serialize;

/// What the separation is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SeparationStateDto {
    /// Not asked for, or nothing is being translated.
    Off,
    /// Getting ready; what is heard is translated whole meanwhile.
    Preparing,
    /// Telling two voices apart.
    On,
    /// Gave up, for the reason in `fallback`.
    FellBack,
}

/// Why two voices are no longer told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SeparationFallbackDto {
    /// The computer does not keep up.
    TooSlow,
    /// The translation service refused a second session.
    SecondSessionRefused,
    /// The separator is missing or could not start.
    Unavailable,
}

impl From<SeparationFallback> for SeparationFallbackDto {
    fn from(reason: SeparationFallback) -> Self {
        match reason {
            SeparationFallback::TooSlow => Self::TooSlow,
            SeparationFallback::SecondSessionRefused => Self::SecondSessionRefused,
            SeparationFallback::Unavailable => Self::Unavailable,
        }
    }
}

/// Separation in the snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeparationDto {
    /// Whether this computer has what separation needs.
    pub available: bool,
    /// What it is doing.
    pub state: SeparationStateDto,
    /// Why it gave up; `null` unless it did.
    pub fallback: Option<SeparationFallbackDto>,
}

impl From<SeparationSnapshot> for SeparationDto {
    fn from(separation: SeparationSnapshot) -> Self {
        let (state, fallback) = match separation.state {
            SeparationState::Off => (SeparationStateDto::Off, None),
            SeparationState::Preparing => (SeparationStateDto::Preparing, None),
            SeparationState::On => (SeparationStateDto::On, None),
            SeparationState::FellBack(reason) => {
                (SeparationStateDto::FellBack, Some(reason.into()))
            }
        };
        Self {
            available: separation.available,
            state,
            fallback,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sent(state: SeparationState) -> serde_json::Value {
        let separation = SeparationSnapshot {
            available: true,
            state,
        };
        serde_json::to_value(SeparationDto::from(separation)).unwrap()
    }

    #[test]
    fn the_reason_goes_with_giving_up_only() {
        assert_eq!(
            sent(SeparationState::On),
            json!({ "available": true, "state": "on", "fallback": null })
        );
        for (reason, name) in [
            (SeparationFallback::TooSlow, "tooSlow"),
            (
                SeparationFallback::SecondSessionRefused,
                "secondSessionRefused",
            ),
            (SeparationFallback::Unavailable, "unavailable"),
        ] {
            assert_eq!(
                sent(SeparationState::FellBack(reason)),
                json!({ "available": true, "state": "fellBack", "fallback": name })
            );
        }
    }
}
