//! Complete engine state: what a window reads when it opens.

use anyvox_core::api::snapshot::{DirectionSnapshot, EngineSnapshot};
use serde::Serialize;

use crate::dto::api_keys::ApiKeysDto;
use crate::dto::assembly::AssemblyDto;
use crate::dto::connection::ConnectionDto;
use crate::dto::devices::DevicesDto;
use crate::dto::millis;
use crate::dto::mode::{ModeDto, TryVoiceDto};
use crate::dto::pricing::PricingDto;
use crate::dto::recording::RecordingDto;
use crate::dto::separation::SeparationDto;
use crate::dto::settings::{SettingsDto, VoiceDto};
use crate::dto::state::{OutputRouteDto, SessionStateDto};
use crate::dto::usage::{SavedUsageDto, UsageDto};

/// State of one direction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectionSnapshotDto {
    /// Session state.
    pub state: SessionStateDto,
    /// What the direction plays out.
    pub output: OutputRouteDto,
    /// Last error code, cleared when the direction recovers.
    pub last_error: Option<&'static str>,
    /// Whether the application listened to is not found at the moment.
    pub app_missing: bool,
    /// Whether the speech sent for a while came back without any sound.
    pub untranslated: bool,
    /// Most recent latency, in milliseconds.
    pub last_latency_ms: Option<u64>,
    /// Median of recent latencies, in milliseconds.
    pub median_latency_ms: Option<u64>,
    /// Translated audio waiting to be played, in milliseconds.
    pub playback_backlog_ms: u64,
    /// Translated audio blocks lost before playback.
    pub dropped_translation: u64,
    /// Captured chunks dropped before reaching the service.
    pub dropped_outgoing: u64,
    /// Blocks in which the session refused audio.
    pub send_errors: u64,
    /// Connection quality.
    pub connection: ConnectionDto,
}

impl From<&DirectionSnapshot> for DirectionSnapshotDto {
    fn from(direction: &DirectionSnapshot) -> Self {
        Self {
            state: direction.state.into(),
            output: direction.output.into(),
            last_error: direction.last_error.map(|code| code.as_str()),
            app_missing: direction.app_missing,
            untranslated: direction.untranslated,
            last_latency_ms: direction.last_latency.map(millis),
            median_latency_ms: direction.median_latency.map(millis),
            playback_backlog_ms: millis(direction.playback_backlog),
            dropped_translation: direction.dropped_translation,
            dropped_outgoing: direction.dropped_outgoing,
            send_errors: direction.send_errors,
            connection: direction.connection.into(),
        }
    }
}

/// Everything a window needs to render. Holds whether an API key is stored,
/// never the key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDto {
    /// Current mode.
    pub mode: ModeDto,
    /// Chains of the current mode: where each listens and plays.
    pub assembly: AssemblyDto,
    /// State of the sentence-by-sentence playback ("try my voice", or the
    /// "speak" mode played sentence by sentence).
    pub sentence: TryVoiceDto,
    /// Recording kept in memory ("speak" mode with a file as output).
    pub recording: RecordingDto,
    /// Global translation switch.
    pub translation_enabled: bool,
    /// Time since translation was switched on, in milliseconds.
    pub translation_elapsed_ms: u64,
    /// Outbound direction.
    pub outbound: DirectionSnapshotDto,
    /// Inbound direction.
    pub inbound: DirectionSnapshotDto,
    /// Two people speaking at once, told apart in the inbound direction.
    pub separation: SeparationDto,
    /// Each person heard given a voice of their own, likewise.
    pub people: SeparationDto,
    /// Voice of each person, chosen or suggested.
    pub people_voices: Vec<VoiceDto>,
    /// Current settings.
    pub settings: SettingsDto,
    /// Available devices and applications.
    pub devices: DevicesDto,
    /// Usage and cost.
    pub usage: UsageDto,
    /// Whether `usage` goes on from what the previous runs saved.
    pub saved_usage: SavedUsageDto,
    /// Date of the prices and limit of the free tier.
    pub pricing: PricingDto,
    /// Whether the API key in use is stored.
    pub api_key_present: bool,
    /// Which keys are stored and which one is in use.
    pub api_keys: ApiKeysDto,
    /// Engine events the shell missed so far.
    pub dropped_events: u64,
}

impl From<EngineSnapshot> for SnapshotDto {
    fn from(snapshot: EngineSnapshot) -> Self {
        Self {
            mode: snapshot.mode.into(),
            assembly: (&snapshot.assembly).into(),
            sentence: snapshot.sentence.into(),
            recording: snapshot.recording.into(),
            translation_enabled: snapshot.translation_enabled,
            translation_elapsed_ms: millis(snapshot.translation_elapsed),
            outbound: (&snapshot.outbound).into(),
            inbound: (&snapshot.inbound).into(),
            separation: snapshot.separation.into(),
            people: snapshot.people.into(),
            people_voices: snapshot.people_voices.iter().map(Into::into).collect(),
            settings: (&snapshot.settings).into(),
            devices: snapshot.devices.into(),
            usage: snapshot.usage.into(),
            saved_usage: snapshot.saved_usage.into(),
            pricing: snapshot.pricing.into(),
            api_key_present: snapshot.api_key_present,
            api_keys: snapshot.api_keys.into(),
            dropped_events: snapshot.dropped_events,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::api::saved_usage::SavedUsage;

    #[test]
    fn default_snapshot_is_off_without_key() {
        let json = serde_json::to_value(SnapshotDto::from(EngineSnapshot::default())).unwrap();
        assert_eq!(json["translationEnabled"], false);
        assert_eq!(json["mode"], "call");
        assert_eq!(json["sentence"]["phase"], "idle");
        assert_eq!(json["apiKeyPresent"], false);
        assert_eq!(
            json["apiKeys"],
            serde_json::json!({ "free": false, "paid": false, "active": "free" })
        );
        assert_eq!(json["outbound"]["state"]["name"], "off");
        assert_eq!(json["devices"]["virtualMic"]["status"], "missing");
        assert_eq!(
            json["devices"]["inUse"]["microphone"],
            serde_json::Value::Null
        );
        assert_eq!(
            json["recording"],
            serde_json::json!({ "state": "empty", "durationMs": 0, "saving": false })
        );
        assert!(json["assembly"].is_object());
        assert_eq!(json["savedUsage"], "read");
        assert_eq!(
            json["separation"],
            serde_json::json!({ "available": false, "state": "off", "fallback": null })
        );
        assert_eq!(json["people"], json["separation"]);
        assert_eq!(json["peopleVoices"].as_array().map(Vec::len), Some(4));
    }

    #[test]
    fn a_window_opened_later_reads_what_became_of_the_usage() {
        for (state, name) in [(SavedUsage::Unread, "unread"), (SavedUsage::Reset, "reset")] {
            let snapshot = EngineSnapshot {
                saved_usage: state,
                ..EngineSnapshot::default()
            };
            let json = serde_json::to_value(SnapshotDto::from(snapshot)).unwrap();
            assert_eq!(json["savedUsage"], name);
        }
    }
}
