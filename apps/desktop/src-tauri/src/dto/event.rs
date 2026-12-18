//! Engine events, as sent to the interface.

use anyvox_core::api::event::EngineEvent;
use serde::Serialize;

use crate::dto::api_keys::ApiKeysDto;
use crate::dto::connection::ConnectionDto;
use crate::dto::millis;
use crate::dto::mode::{ModeDto, TryVoiceDto};
use crate::dto::recording::RecordingDto;
use crate::dto::separation::SeparationDto;
use crate::dto::settings::SettingsDto;
use crate::dto::state::{DirectionDto, OutputRouteDto, SessionStateDto};
use crate::dto::usage::{SavedUsageDto, SpendingPeriodDto, UsageDto};

/// Change notification for the interface. Level frames travel apart (see
/// [`crate::dto::levels::LevelsDto`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum EventDto {
    /// The global switch changed.
    TranslationEnabledChanged(bool),
    /// Milliseconds since translation was switched on.
    TranslationElapsed(u64),
    /// Settings changed (boxed: by far the largest event).
    SettingsChanged(Box<SettingsDto>),
    /// A direction's session state changed.
    StateChanged {
        /// Direction concerned.
        direction: DirectionDto,
        /// New state.
        state: SessionStateDto,
    },
    /// What a direction plays out changed.
    OutputRouteChanged {
        /// Direction concerned.
        direction: DirectionDto,
        /// New route.
        output: OutputRouteDto,
    },
    /// An error to show, as a code; `direction` is `null` when it concerns both.
    Error {
        /// Direction concerned, if any.
        direction: Option<DirectionDto>,
        /// Error code.
        code: &'static str,
    },
    /// Devices or applications changed: re-read the snapshot.
    DevicesChanged,
    /// Usage figures changed.
    UsageChanged(UsageDto),
    /// The saved usage was read at last, reset, or its reset dismissed.
    SavedUsageChanged(SavedUsageDto),
    /// A spending threshold was reached. Without the amounts: windows that
    /// must never show a cost receive it too.
    SpendingAlert {
        /// Period whose threshold is reached.
        period: SpendingPeriodDto,
    },
    /// After a key was stored, deleted or selected: whether the key in use
    /// is stored.
    ApiKeyPresenceChanged(bool),
    /// The stored keys or the slot in use changed.
    ApiKeysChanged(ApiKeysDto),
    /// Another key is used from now on: key errors no longer apply.
    KeyInUseChanged,
    /// A new latency measurement.
    LatencyMeasured {
        /// Direction concerned.
        direction: DirectionDto,
        /// Latency in milliseconds.
        latency_ms: u64,
    },
    /// A direction's connection quality changed.
    ConnectionChanged {
        /// Direction concerned.
        direction: DirectionDto,
        /// New quality.
        connection: ConnectionDto,
    },
    /// A direction's speech goes untranslated, or is translated again.
    UntranslatedChanged {
        /// Direction concerned.
        direction: DirectionDto,
        /// Whether it goes untranslated.
        untranslated: bool,
    },
    /// The separation of two voices started, stopped or gave up.
    SeparationChanged(SeparationDto),
    /// Giving each person a voice of their own started, stopped or gave up.
    PeopleChanged(SeparationDto),
    /// The engine switched mode.
    ModeChanged(ModeDto),
    /// The "try my voice" state changed.
    TryVoiceChanged(TryVoiceDto),
    /// The "speak" recording changed (once a second at most while it grows).
    RecordingChanged(RecordingDto),
}

impl EventDto {
    /// Mirror of `event`; `None` for level frames and for events this shell
    /// does not know yet.
    pub fn from_engine(event: &EngineEvent) -> Option<Self> {
        Some(match event {
            EngineEvent::TranslationEnabledChanged(on) => Self::TranslationEnabledChanged(*on),
            EngineEvent::TranslationElapsed(elapsed) => Self::TranslationElapsed(millis(*elapsed)),
            EngineEvent::SettingsChanged(settings) => {
                Self::SettingsChanged(Box::new(settings.into()))
            }
            EngineEvent::StateChanged { direction, state } => Self::StateChanged {
                direction: (*direction).into(),
                state: (*state).into(),
            },
            EngineEvent::OutputRouteChanged { direction, output } => Self::OutputRouteChanged {
                direction: (*direction).into(),
                output: (*output).into(),
            },
            EngineEvent::Error { direction, code } => Self::Error {
                direction: direction.map(Into::into),
                code: code.as_str(),
            },
            EngineEvent::DevicesChanged => Self::DevicesChanged,
            EngineEvent::UsageChanged(usage) => Self::UsageChanged((*usage).into()),
            EngineEvent::SavedUsageChanged(state) => Self::SavedUsageChanged((*state).into()),
            EngineEvent::SpendingAlert(alert) => Self::SpendingAlert {
                period: alert.period.into(),
            },
            EngineEvent::ApiKeyPresenceChanged(present) => Self::ApiKeyPresenceChanged(*present),
            EngineEvent::ApiKeysChanged(keys) => Self::ApiKeysChanged((*keys).into()),
            EngineEvent::KeyInUseChanged => Self::KeyInUseChanged,
            EngineEvent::LatencyMeasured { direction, latency } => Self::LatencyMeasured {
                direction: (*direction).into(),
                latency_ms: millis(*latency),
            },
            EngineEvent::ConnectionChanged { direction, quality } => Self::ConnectionChanged {
                direction: (*direction).into(),
                connection: (*quality).into(),
            },
            EngineEvent::UntranslatedChanged {
                direction,
                untranslated,
            } => Self::UntranslatedChanged {
                direction: (*direction).into(),
                untranslated: *untranslated,
            },
            EngineEvent::SeparationChanged(separation) => {
                Self::SeparationChanged((*separation).into())
            }
            EngineEvent::PeopleChanged(people) => Self::PeopleChanged((*people).into()),
            EngineEvent::ModeChanged(mode) => Self::ModeChanged((*mode).into()),
            EngineEvent::TryVoiceChanged(state) => Self::TryVoiceChanged((*state).into()),
            EngineEvent::RecordingChanged(recording) => Self::RecordingChanged((*recording).into()),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::api::levels::LevelsFrame;
    use anyvox_core::config::direction::Direction;
    use anyvox_core::error::ErrorCode;
    use serde_json::json;

    #[test]
    fn errors_are_codes() {
        let event = EngineEvent::Error {
            direction: Some(Direction::Outbound),
            code: ErrorCode::QuotaExceeded,
        };
        let dto = EventDto::from_engine(&event).unwrap();
        assert_eq!(
            serde_json::to_value(dto).unwrap(),
            json!({ "type": "error", "data": { "direction": "outbound", "code": "quota_exceeded" } })
        );
    }

    #[test]
    fn unit_and_flag_events_are_tagged() {
        let devices = EventDto::from_engine(&EngineEvent::DevicesChanged).unwrap();
        assert_eq!(
            serde_json::to_value(devices).unwrap(),
            json!({ "type": "devicesChanged" })
        );
        let key = EventDto::from_engine(&EngineEvent::ApiKeyPresenceChanged(true)).unwrap();
        assert_eq!(
            serde_json::to_value(key).unwrap(),
            json!({ "type": "apiKeyPresenceChanged", "data": true })
        );
        let in_use = EventDto::from_engine(&EngineEvent::KeyInUseChanged).unwrap();
        assert_eq!(
            serde_json::to_value(in_use).unwrap(),
            json!({ "type": "keyInUseChanged" })
        );
    }

    #[test]
    fn recording_changes_carry_the_recording() {
        use anyvox_core::api::recording::{RecordingSnapshot, RecordingState};
        let event = EngineEvent::RecordingChanged(RecordingSnapshot {
            state: RecordingState::Recording,
            duration: std::time::Duration::from_secs(3),
            saving: false,
        });
        assert_eq!(
            serde_json::to_value(EventDto::from_engine(&event).unwrap()).unwrap(),
            json!({
                "type": "recordingChanged",
                "data": { "state": "recording", "durationMs": 3000, "saving": false }
            })
        );
    }

    #[test]
    fn spending_alerts_name_the_period_only() {
        use anyvox_core::metrics::budget::{SpendingAlert, SpendingPeriod};
        use anyvox_core::metrics::cost::UsdMicros;
        let event = EngineEvent::SpendingAlert(SpendingAlert {
            period: SpendingPeriod::Month,
            spent: UsdMicros(2),
            cap: UsdMicros(1),
        });
        assert_eq!(
            serde_json::to_value(EventDto::from_engine(&event).unwrap()).unwrap(),
            json!({ "type": "spendingAlert", "data": { "period": "month" } })
        );
    }

    #[test]
    fn separation_changes_carry_the_separation() {
        use anyvox_core::api::separation::{SeparationSnapshot, SeparationState};
        let separation = SeparationSnapshot {
            available: true,
            state: SeparationState::Preparing,
        };
        for (event, name) in [
            (
                EngineEvent::SeparationChanged(separation),
                "separationChanged",
            ),
            (EngineEvent::PeopleChanged(separation), "peopleChanged"),
        ] {
            assert_eq!(
                serde_json::to_value(EventDto::from_engine(&event).unwrap()).unwrap(),
                json!({
                    "type": name,
                    "data": { "available": true, "state": "preparing", "fallback": null }
                })
            );
        }
    }

    #[test]
    fn levels_are_not_events() {
        let levels = EngineEvent::Levels(LevelsFrame::default());
        assert_eq!(EventDto::from_engine(&levels), None);
    }
}
