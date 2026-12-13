//! Quota shared by both directions. The quota belongs to the key's project,
//! not to a direction: a quota block of one direction blocks the other
//! (without a second notice), an attempt made by one restarts the other's
//! wait (one attempt per quota retry period for the whole engine), and a
//! session that works again lifts the other's block.

use crate::config::direction::Direction;
use crate::engine::engine::Engine;
use crate::session::state::{BlockCause, SessionState};

impl Engine {
    /// After `from` ran: passes its quota state on to the other direction.
    pub(super) fn share_quota(&mut self, from: Direction) {
        let (source, target) = match from {
            Direction::Outbound => (&mut self.outbound, &mut self.inbound),
            Direction::Inbound => (&mut self.inbound, &mut self.outbound),
        };
        let Some(source) = source.supervisor_mut() else {
            return;
        };
        let blocked = source.block_cause() == Some(BlockCause::Quota);
        let retrying = source.is_retrying_quota();
        let serving = matches!(
            source.state(),
            SessionState::Streaming
                | SessionState::Idle
                | SessionState::Renewing
                | SessionState::Warm
        );
        let Some(supervisor) = target.supervisor_mut() else {
            return;
        };
        let cause = supervisor.block_cause();
        if blocked && cause.is_none() && !supervisor.is_retrying_quota() {
            // The notice was given by `from`.
            supervisor.restore_block(BlockCause::Quota);
        } else if retrying && cause == Some(BlockCause::Quota) {
            supervisor.quota_retried_elsewhere();
        } else if serving && cause == Some(BlockCause::Quota) {
            supervisor.unblock();
        } else {
            return;
        }
        target.refresh(&mut self.events);
    }
}
