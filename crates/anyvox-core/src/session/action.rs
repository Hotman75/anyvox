//! Outputs of the session state machine, executed by the supervisor.

use crate::api::snapshot::OutputRoute;
use crate::error::ErrorCode;
use crate::session::id::SessionId;

/// Where audio coming from speech detection goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SendRoute {
    /// Nothing is sent; audio is discarded, and so is any held audio.
    #[default]
    Discard,
    /// Audio is held (pre-roll) until a session is ready.
    Hold,
    /// Audio is sent to this session, held audio first.
    Send(SessionId),
}

/// Which session's translated audio is played.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PlayRoute {
    /// Session whose translated audio is played now.
    pub current: Option<SessionId>,
    /// Session whose translated audio is kept, to be played once `current`
    /// has finished (during a renewal).
    pub next: Option<SessionId>,
}

/// Instruction from the state machine to its supervisor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Open a session with the current configuration.
    Open(SessionId),
    /// Close the session. Its end is reported back as
    /// [`MachineEvent::SessionClosed`](crate::session::event::MachineEvent::SessionClosed);
    /// until then it still counts as open.
    Close(SessionId),
    /// Tell the session the current audio stream has ended.
    EndAudioStream(SessionId),
    /// Change where outgoing audio goes.
    Route(SendRoute),
    /// Change whose translated audio is played.
    Play(PlayRoute),
    /// Change what the direction plays out.
    Output(OutputRoute),
    /// Report an error to the interface.
    ReportError(ErrorCode),
    /// Ask for the renewal slot shared by both directions; answered by
    /// [`MachineEvent::RenewalSlotGranted`](crate::session::event::MachineEvent::RenewalSlotGranted).
    RequestRenewalSlot,
    /// Give the renewal slot back, or withdraw a pending request.
    ReleaseRenewalSlot,
}
