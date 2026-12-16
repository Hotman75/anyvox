//! Session state, direction and output route, as stable lowercase names.

use anyvox_core::api::snapshot::OutputRoute;
use anyvox_core::config::direction::Direction;
use anyvox_core::session::state::{BlockCause, SessionState};
use serde::{Deserialize, Serialize};

/// One of the two translation directions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DirectionDto {
    /// The user's voice, translated and sent to the call.
    Outbound,
    /// The call's audio, translated and played to the user.
    Inbound,
}

impl From<Direction> for DirectionDto {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::Outbound => Self::Outbound,
            Direction::Inbound => Self::Inbound,
        }
    }
}

impl From<DirectionDto> for Direction {
    fn from(direction: DirectionDto) -> Self {
        match direction {
            DirectionDto::Outbound => Self::Outbound,
            DirectionDto::Inbound => Self::Inbound,
        }
    }
}

/// Session state of one direction; `blockCause` is set only when blocked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStateDto {
    /// State name (`off`, `dormant`, `connecting`, `streaming`, `idle`,
    /// `renewing`, `warm`, `backoff`, `blocked`).
    pub name: &'static str,
    /// Why the direction is blocked (`keyMissing`, `keyRejected`,
    /// `keyVerification`, `billingStopped`, `quota`, `budget`, `configuration`).
    pub block_cause: Option<&'static str>,
}

impl From<SessionState> for SessionStateDto {
    fn from(state: SessionState) -> Self {
        let (name, block_cause) = match state {
            SessionState::Off => ("off", None),
            SessionState::Dormant => ("dormant", None),
            SessionState::Connecting => ("connecting", None),
            SessionState::Streaming => ("streaming", None),
            SessionState::Idle => ("idle", None),
            SessionState::Renewing => ("renewing", None),
            SessionState::Warm => ("warm", None),
            SessionState::Backoff => ("backoff", None),
            SessionState::Blocked(cause) => ("blocked", Some(block_cause_name(cause))),
        };
        Self { name, block_cause }
    }
}

fn block_cause_name(cause: BlockCause) -> &'static str {
    match cause {
        BlockCause::KeyMissing => "keyMissing",
        BlockCause::KeyRejected => "keyRejected",
        BlockCause::VerificationRequired => "keyVerification",
        BlockCause::BillingStopped => "billingStopped",
        BlockCause::Quota => "quota",
        BlockCause::Budget => "budget",
        BlockCause::Configuration => "configuration",
    }
}

/// What a direction plays out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputRouteDto {
    /// The translation.
    Translation,
    /// Silence.
    Silence,
    /// The original voice.
    Original,
}

impl From<OutputRoute> for OutputRouteDto {
    fn from(route: OutputRoute) -> Self {
        match route {
            OutputRoute::Translation => Self::Translation,
            OutputRoute::Silence => Self::Silence,
            OutputRoute::Original => Self::Original,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn blocked_state_carries_its_cause() {
        let dto = SessionStateDto::from(SessionState::Blocked(BlockCause::Quota));
        assert_eq!(
            serde_json::to_value(dto).unwrap(),
            json!({ "name": "blocked", "blockCause": "quota" })
        );
        let off = SessionStateDto::from(SessionState::Off);
        assert_eq!(
            serde_json::to_value(off).unwrap(),
            json!({ "name": "off", "blockCause": null })
        );
    }

    #[test]
    fn direction_round_trips() {
        let parsed: DirectionDto = serde_json::from_value(json!("inbound")).unwrap();
        assert_eq!(Direction::from(parsed), Direction::Inbound);
        assert_eq!(
            serde_json::to_value(DirectionDto::from(Direction::Outbound)).unwrap(),
            json!("outbound")
        );
    }
}
