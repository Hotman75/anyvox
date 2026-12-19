//! A voice for each person heard, as the interface sees it.

use anyvox_core::api::people::{PeopleFallback, PeopleSnapshot, PeopleState};
use serde::Serialize;

/// What telling people apart is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PeopleStateDto {
    /// Not asked for, or nothing is being translated.
    Off,
    /// Getting ready: what is said waits, then everyone has the same voice
    /// if it takes long.
    Preparing,
    /// Giving each person a voice of their own.
    On,
    /// Gave up, for the reason in `fallback`.
    FellBack,
}

/// Why people are no longer told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PeopleFallbackDto {
    /// The computer does not keep up.
    TooSlow,
    /// The translation service refused one more session.
    SessionRefused,
    /// What it needs is missing or could not start.
    Unavailable,
}

impl From<PeopleFallback> for PeopleFallbackDto {
    fn from(reason: PeopleFallback) -> Self {
        match reason {
            PeopleFallback::TooSlow => Self::TooSlow,
            PeopleFallback::SessionRefused => Self::SessionRefused,
            PeopleFallback::Unavailable => Self::Unavailable,
        }
    }
}

/// A voice for each person, in the snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeopleDto {
    /// Whether this computer has what it needs.
    pub available: bool,
    /// What it is doing.
    pub state: PeopleStateDto,
    /// Why it gave up; `null` unless it did.
    pub fallback: Option<PeopleFallbackDto>,
}

impl From<PeopleSnapshot> for PeopleDto {
    fn from(people: PeopleSnapshot) -> Self {
        let (state, fallback) = match people.state {
            PeopleState::Off => (PeopleStateDto::Off, None),
            PeopleState::Preparing => (PeopleStateDto::Preparing, None),
            PeopleState::On => (PeopleStateDto::On, None),
            PeopleState::FellBack(reason) => (PeopleStateDto::FellBack, Some(reason.into())),
        };
        Self {
            available: people.available,
            state,
            fallback,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sent(state: PeopleState) -> serde_json::Value {
        let people = PeopleSnapshot {
            available: true,
            state,
        };
        serde_json::to_value(PeopleDto::from(people)).unwrap()
    }

    #[test]
    fn the_reason_goes_with_giving_up_only() {
        assert_eq!(
            sent(PeopleState::On),
            json!({ "available": true, "state": "on", "fallback": null })
        );
        for (reason, name) in [
            (PeopleFallback::TooSlow, "tooSlow"),
            (PeopleFallback::SessionRefused, "sessionRefused"),
            (PeopleFallback::Unavailable, "unavailable"),
        ] {
            assert_eq!(
                sent(PeopleState::FellBack(reason)),
                json!({ "available": true, "state": "fellBack", "fallback": name })
            );
        }
    }
}
