//! Blocks of [`Machine`]: the cause kept until it is resolved, the notice
//! given once, and the quota attempt made at most once per
//! [`Policy::quota_retry`](crate::session::policy::Policy::quota_retry).
//! The quota belongs to the key's project, not to a direction: an attempt
//! made by the other direction restarts the wait
//! ([`MachineEvent::QuotaRetriedElsewhere`]).

use super::{Machine, Phase};
use crate::ports::clock::Timestamp;
use crate::session::action::Action;
use crate::session::event::MachineEvent;
use crate::session::state::BlockCause;

impl Machine {
    /// Whether a session is being opened past a quota block (a new quota
    /// refusal blocks again without a new notice).
    pub fn is_retrying_quota(&self) -> bool {
        self.quota_retrying
    }

    pub(super) fn blocked(
        &mut self,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        match event {
            // The cause is kept: switching back on returns here.
            MachineEvent::Disable => Phase::Off,
            MachineEvent::Unblock if self.speech.is_active() => self.connect(now, out),
            MachineEvent::Unblock => Phase::Dormant,
            MachineEvent::Block(cause) if self.block != Some(cause) => self.blocked_by(cause, out),
            MachineEvent::QuotaRetriedElsewhere if self.block == Some(BlockCause::Quota) => {
                // The next attempt waits a whole `quota_retry` from now.
                self.blocked_since = Some(now);
                Phase::Blocked
            }
            MachineEvent::Tick if self.quota_retry_due(now) => {
                // The quota may have been restored: one attempt, while
                // speech waits, at most once per `quota_retry`.
                self.block = None;
                self.quota_retrying = true;
                self.connect(now, out)
            }
            _ => Phase::Blocked,
        }
    }

    /// Whether a quota block has lasted [`Policy::quota_retry`] while speech
    /// waits to be translated.
    ///
    /// [`Policy::quota_retry`]: crate::session::policy::Policy::quota_retry
    fn quota_retry_due(&self, now: Timestamp) -> bool {
        self.block == Some(BlockCause::Quota)
            && self.speech.is_active()
            && self
                .blocked_since
                .is_some_and(|since| now >= since + self.policy.quota_retry)
    }

    pub(super) fn blocked_by(&mut self, cause: BlockCause, out: &mut Vec<Action>) -> Phase {
        self.failures = 0;
        self.latch(cause, out);
        Phase::Blocked
    }

    /// Records the cause of a block, until [`MachineEvent::Unblock`].
    pub(super) fn latch(&mut self, cause: BlockCause, out: &mut Vec<Action>) {
        self.block = Some(cause);
        // A periodic quota attempt refused again was already reported.
        let repeated = std::mem::take(&mut self.quota_retrying) && cause == BlockCause::Quota;
        if !repeated {
            out.push(Action::ReportError(cause.error_code()));
        }
    }
}
