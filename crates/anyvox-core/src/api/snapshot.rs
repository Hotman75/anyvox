//! Complete engine state: the single source of truth for any window.

use std::time::Duration;

use crate::api::api_keys::ApiKeysSnapshot;
use crate::api::assembly::Assembly;
use crate::api::connection::ConnectionQuality;
use crate::api::recording::RecordingSnapshot;
use crate::api::saved_usage::SavedUsage;
use crate::api::separation::SeparationSnapshot;
use crate::api::try_voice::TryVoiceSnapshot;
use crate::audio::playback_stats::PlaybackStats;
use crate::config::direction::Direction;
use crate::config::mode::Mode;
use crate::config::pricing::PriceList;
use crate::config::settings::Settings;
use crate::config::voices::VoiceChoice;
use crate::error::ErrorCode;
use crate::metrics::usage::UsageSnapshot;
use crate::people::MAX_PEOPLE;
use crate::ports::app_audio::AppAudioInfo;
use crate::ports::devices::{DeviceId, DeviceInfo};
use crate::ports::virtual_mic::VirtualMicStatus;
use crate::session::state::SessionState;

/// What a direction currently plays out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OutputRoute {
    /// The translation.
    Translation,
    /// Silence (for example the first seconds of a connection).
    Silence,
    /// The original voice. Inbound, Anyvox plays nothing: the call
    /// application already plays the original.
    #[default]
    Original,
}

/// State of one direction. Whether it takes part in the global switch is in
/// [`Settings`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirectionSnapshot {
    /// Session state.
    pub state: SessionState,
    /// What the direction plays out.
    pub output: OutputRoute,
    /// Last error, cleared when the direction recovers.
    pub last_error: Option<ErrorCode>,
    /// The application listened to is not among those producing audio.
    /// Unlike `last_error`, it stays while the session itself works (on
    /// silence).
    pub app_missing: bool,
    /// Speech has been sent for a while and only silence came back: it may
    /// already be in the language translated into.
    pub untranslated: bool,
    /// Most recent latency measurement.
    pub last_latency: Option<Duration>,
    /// Median of recent latency measurements.
    pub median_latency: Option<Duration>,
    /// Translated audio waiting to be played (shown when large).
    pub playback_backlog: Duration,
    /// Holes in the played translation and ends of stream sent (counting only).
    pub playback: PlaybackStats,
    /// Translated audio blocks lost before playback so far (receive queue
    /// or renewal buffer full); non-zero means the translation had holes.
    pub dropped_translation: u64,
    /// Captured audio chunks dropped before reaching the service so far (the
    /// send queue was full); non-zero means the service missed some speech.
    pub dropped_outgoing: u64,
    /// Blocks in which the session refused audio so far (its queue was full,
    /// it was not ready or it was closed); the refused chunks stay queued
    /// and are sent again.
    pub send_errors: u64,
    /// Connection quality: normal, weak, or translation impossible and why.
    pub connection: ConnectionQuality,
}

/// Available devices and applications. Selections are in [`Settings`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevicesSnapshot {
    /// Recording endpoints.
    pub capture: Vec<DeviceInfo>,
    /// Playback endpoints.
    pub render: Vec<DeviceInfo>,
    /// Applications currently producing audio.
    pub apps: Vec<AppAudioInfo>,
    /// Whether per-application capture is supported.
    pub app_capture_supported: bool,
    /// Virtual microphone status.
    pub virtual_mic: VirtualMicStatus,
    /// Devices the chains of the mode actually use.
    pub in_use: DevicesInUse,
}

impl Default for DevicesSnapshot {
    fn default() -> Self {
        Self {
            capture: Vec::new(),
            render: Vec::new(),
            apps: Vec::new(),
            app_capture_supported: false,
            virtual_mic: VirtualMicStatus::Missing,
            in_use: DevicesInUse::default(),
        }
    }
}

/// A device a chain uses, with its name (the system default shows which
/// device it is).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UsedDevice {
    /// Device identifier.
    pub id: DeviceId,
    /// Name shown to the user.
    pub name: String,
}

/// Devices the chains of the current mode use; `None` where the chain is
/// not part of the mode or its device is missing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct DevicesInUse {
    /// Microphone of the voice chain.
    pub microphone: Option<UsedDevice>,
    /// Output of the voice chain (the cable, or a playback device).
    pub voice_output: Option<UsedDevice>,
    /// Output of the listening chain (the headphones).
    pub listen_output: Option<UsedDevice>,
}

/// Everything a window needs to render, without the API key itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngineSnapshot {
    /// Current mode.
    pub mode: Mode,
    /// Chains of the current mode: where each listens and plays.
    pub assembly: Assembly,
    /// State of the sentence-by-sentence playback ("try my voice", or the
    /// "speak" mode played sentence by sentence; idle otherwise).
    pub sentence: TryVoiceSnapshot,
    /// Recording kept in memory ("speak" mode with a file as output).
    pub recording: RecordingSnapshot,
    /// Global translation switch.
    pub translation_enabled: bool,
    /// Time since translation was last switched on (zero when off); drives
    /// the pill's timer.
    pub translation_elapsed: Duration,
    /// Outbound direction.
    pub outbound: DirectionSnapshot,
    /// Inbound direction.
    pub inbound: DirectionSnapshot,
    /// Separation of two people speaking at once, in the inbound direction.
    pub separation: SeparationSnapshot,
    /// A voice for each person heard, in the inbound direction.
    pub people: SeparationSnapshot,
    /// Voice of each person: the one chosen in [`Settings`], or the default.
    pub people_voices: [VoiceChoice; MAX_PEOPLE],
    /// Current settings (languages, voice, selections, preferences).
    pub settings: Settings,
    /// Available devices and applications.
    pub devices: DevicesSnapshot,
    /// Usage and cost.
    pub usage: UsageSnapshot,
    /// Whether `usage` goes on from what the previous runs saved.
    pub saved_usage: SavedUsage,
    /// Prices the costs are estimated from, and the free tier's limit.
    pub pricing: PriceList,
    /// Whether the API key in use (the active slot) is stored.
    pub api_key_present: bool,
    /// Which keys are stored and which slot is in use.
    pub api_keys: ApiKeysSnapshot,
    /// Events the shell missed so far, not having read them in time (level
    /// frames, then the oldest held events); filled in by the engine thread.
    pub dropped_events: u64,
}

impl EngineSnapshot {
    /// State of `direction`.
    pub fn direction(&self, direction: Direction) -> &DirectionSnapshot {
        match direction {
            Direction::Outbound => &self.outbound,
            Direction::Inbound => &self.inbound,
        }
    }

    /// Mutable state of `direction`.
    pub fn direction_mut(&mut self, direction: Direction) -> &mut DirectionSnapshot {
        match direction {
            Direction::Outbound => &mut self.outbound,
            Direction::Inbound => &mut self.inbound,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_off_without_key() {
        let snapshot = EngineSnapshot::default();
        assert!(!snapshot.translation_enabled);
        assert!(!snapshot.api_key_present);
        assert_eq!(snapshot.translation_elapsed, Duration::ZERO);
        for direction in Direction::ALL {
            assert_eq!(snapshot.direction(direction).state, SessionState::Off);
        }
    }

    #[test]
    fn direction_mut_targets_the_right_side() {
        let mut snapshot = EngineSnapshot::default();
        snapshot.direction_mut(Direction::Inbound).output = OutputRoute::Translation;
        assert_eq!(snapshot.inbound.output, OutputRoute::Translation);
        assert_eq!(snapshot.outbound.output, OutputRoute::Original);
    }
}
