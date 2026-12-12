//! A scenario: how the fake behaves on every connection.

mod builtin;
mod loader;

pub use loader::{LoadError, RecordedFrame, RecordedKind, Recording};

use crate::behavior::faults::{HandshakeBehavior, SetupBehavior, TimedFault};
use crate::behavior::goaway::GoAwayBehavior;
use crate::behavior::idle::IdleBehavior;
use crate::behavior::translate::TranslateBehavior;

/// Behaviour applied to each connection. Start from a built-in constructor
/// ([`Scenario::normal`] and the others) and adjust the fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    /// Answer to the HTTP upgrade.
    pub handshake: HandshakeBehavior,
    /// Answer to the `setup` message.
    pub setup: SetupBehavior,
    /// Translation once set up.
    pub translate: TranslateBehavior,
    /// `goAway`, if any.
    pub goaway: Option<GoAwayBehavior>,
    /// Inactivity closure, if any.
    pub idle: Option<IdleBehavior>,
    /// Fault injected after setup, if any.
    pub fault: Option<TimedFault>,
    /// Sends JSON in text frames instead of binary ones (the service uses
    /// binary frames).
    pub text_frames: bool,
    /// Replays this recording after the `setup` message instead of
    /// translating; the other behaviours are then ignored, except the key
    /// check.
    pub replay: Option<Recording>,
}
