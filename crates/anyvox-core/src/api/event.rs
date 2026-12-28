//! Events emitted by the engine. A window reads the snapshot first, then
//! applies these events.

use std::time::Duration;

use crate::api::api_keys::ApiKeysSnapshot;
use crate::api::connection::ConnectionQuality;
use crate::api::envelope::EnvelopeBatch;
use crate::api::levels::LevelsFrame;
use crate::api::recording::RecordingSnapshot;
use crate::api::saved_usage::SavedUsage;
use crate::api::snapshot::OutputRoute;
use crate::api::try_voice::TryVoiceSnapshot;
use crate::config::direction::Direction;
use crate::config::mode::Mode;
use crate::config::settings::Settings;
use crate::error::ErrorCode;
use crate::metrics::budget::SpendingAlert;
use crate::metrics::usage::UsageSnapshot;
use crate::session::state::SessionState;
use crate::text::fragment::TextFragment;

/// Change notification from the engine.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[allow(
    clippy::large_enum_variant,
    reason = "settings change rarely; boxing them would change the public variant"
)]
pub enum EngineEvent {
    /// The global translation switch changed.
    TranslationEnabledChanged(bool),
    /// The pause of translation changed (see
    /// [`EngineCommand::SetTranslationPaused`](crate::api::command::EngineCommand::SetTranslationPaused)).
    TranslationPausedChanged(bool),
    /// Time since translation was switched on, emitted about once per second
    /// while it is on (the pill's timer).
    TranslationElapsed(Duration),
    /// Settings changed (by a command or by the engine, such as recent languages).
    SettingsChanged(Settings),
    /// A direction's session state changed.
    StateChanged {
        /// Direction concerned.
        direction: Direction,
        /// New state.
        state: SessionState,
    },
    /// What a direction plays out changed.
    OutputRouteChanged {
        /// Direction concerned.
        direction: Direction,
        /// New route.
        output: OutputRoute,
    },
    /// A piece of what was said or of its translation, to show on screen.
    /// Private: never log its text (its `Debug` hides it).
    Text {
        /// Direction concerned.
        direction: Direction,
        /// The words.
        fragment: TextFragment,
    },
    /// An error to show; `direction` is `None` when it concerns both.
    Error {
        /// Direction concerned, if any.
        direction: Option<Direction>,
        /// What went wrong.
        code: ErrorCode,
    },
    /// Devices, applications or the virtual microphone changed; re-read the snapshot.
    DevicesChanged,
    /// Usage and cost figures changed.
    UsageChanged(UsageSnapshot),
    /// The saved usage was read at last, reset, or its reset dismissed.
    SavedUsageChanged(SavedUsage),
    /// A spending threshold is reached (told once per day or month).
    SpendingAlert(SpendingAlert),
    /// An API key was stored, deleted or selected; carries whether the key
    /// in use is stored.
    ApiKeyPresenceChanged(bool),
    /// The stored keys or the slot in use changed.
    ApiKeysChanged(ApiKeysSnapshot),
    /// Another key is used from now on (another slot, or a new key in the
    /// same slot): errors tied to the previous key no longer apply.
    KeyInUseChanged,
    /// A new latency measurement (speech onset to first translated sound).
    LatencyMeasured {
        /// Direction concerned.
        direction: Direction,
        /// Measured latency.
        latency: Duration,
    },
    /// New audio levels (only while levels are subscribed).
    Levels(LevelsFrame),
    /// Sound traces of one direction: its windows changed since the last
    /// batch (only while levels are subscribed, about 20 times a second).
    Envelope {
        /// Direction concerned.
        direction: Direction,
        /// Its windows.
        batch: EnvelopeBatch,
    },
    /// The engine switched to another mode.
    ModeChanged(Mode),
    /// The "try my voice" state changed.
    TryVoiceChanged(TryVoiceSnapshot),
    /// The "speak" recording kept in memory changed: started, grown by a
    /// second, stopped, saving or not, discarded.
    RecordingChanged(RecordingSnapshot),
    /// Translation was switched off: how its playback went (counts only).
    PlaybackSummary {
        /// Direction concerned.
        direction: Direction,
        /// Times the translation ran dry while being played.
        gaps: u64,
        /// Total duration of those holes, in milliseconds.
        gap_ms: u64,
        /// How long the output starved because the computer was late, in
        /// milliseconds.
        stall_ms: u64,
        /// Longest translated audio that waited to be played, in
        /// milliseconds.
        max_backlog_ms: u64,
    },
    /// A direction's connection quality changed.
    ConnectionChanged {
        /// Direction concerned.
        direction: Direction,
        /// New quality.
        quality: ConnectionQuality,
    },
    /// A direction's speech comes back without any translated sound, or is
    /// translated again (see `DirectionSnapshot::untranslated`).
    UntranslatedChanged {
        /// Direction concerned.
        direction: Direction,
        /// Whether it goes untranslated.
        untranslated: bool,
    },
}
