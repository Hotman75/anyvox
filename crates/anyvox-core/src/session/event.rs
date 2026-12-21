//! Inputs of the session state machine.

use std::time::Duration;

use crate::session::close_reason::CloseReason;
use crate::session::id::SessionId;
use crate::session::state::BlockCause;

/// Something the state machine reacts to. Session events carry the
/// [`SessionId`] they concern; events about sessions the machine no longer
/// tracks are ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineEvent {
    /// The user switched translation on for this direction.
    Enable,
    /// The user switched translation off for this direction.
    Disable,
    /// The user paused translation (an aside during the call): nothing is
    /// sent and no new translation is played, the sessions staying open
    /// until the idle closure. Independent of [`MachineEvent::Enable`] and
    /// [`MachineEvent::Disable`]: the pause lasts until
    /// [`MachineEvent::Resume`].
    Pause,
    /// The user resumed translation after [`MachineEvent::Pause`]: the next
    /// speech is sent at once on the session kept open, or opens one.
    Resume,
    /// Speech detection: speech began. Pre-roll audio follows.
    SpeechStarted,
    /// Speech detection: speech ended.
    SpeechEnded,
    /// The target language or the voice changed: the next sessions use the
    /// new configuration and the current one is replaced without a gap.
    ConfigChanged,
    /// Translation must stop for a cause the user has to resolve (for
    /// example the monthly spending cap).
    Block(BlockCause),
    /// The cause of a block was resolved (key stored, cap raised).
    Unblock,
    /// The other direction just tried a session past a quota block: the
    /// quota belongs to the key's project, so this direction's next attempt
    /// waits a whole [`Policy::quota_retry`] from now.
    ///
    /// [`Policy::quota_retry`]: crate::session::policy::Policy::quota_retry
    QuotaRetriedElsewhere,
    /// The session's setup was acknowledged: audio may be sent.
    SessionReady(SessionId),
    /// The session ended, on its own or after the machine asked to close
    /// it (the latter only confirms the closure).
    SessionClosed(SessionId, CloseReason),
    /// The service announced the end of the session within the duration.
    GoAway(SessionId, Duration),
    /// The session produced translated audio with sound (not a block of
    /// zeros).
    AudibleOutput(SessionId),
    /// The audio held while the session opened has all been sent (the
    /// uplink's send queue is empty). Until then, or [`Policy::flush_max`],
    /// the audio stream of a newly ready session is not ended.
    ///
    /// [`Policy::flush_max`]: crate::session::policy::Policy::flush_max
    HeldAudioSent,
    /// The renewal slot shared by both directions was granted.
    RenewalSlotGranted,
    /// Time passed; timers are checked.
    Tick,
}
