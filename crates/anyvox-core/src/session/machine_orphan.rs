//! A replaced session whose replacement was lost while it drained, in
//! [`Machine`]: it is not closed with its replacement but goes on finishing
//! its translation (fed silence if its stream was open) whatever the phase,
//! within the drain's limits; a new main session ready meanwhile takes it
//! back as its own drain. Switched off or blocked, nothing it says is
//! played, so it is closed at once.

use super::{Machine, Phase};
use crate::ports::clock::Timestamp;
use crate::session::action::Action;
use crate::session::event::MachineEvent;
use crate::session::renewal::Drain;

impl Machine {
    /// The orphan drain, while its translation is played: on, between
    /// main sessions (dormant, waiting for room, connecting, backing off).
    /// Off, blocked or paused, it is neither played nor fed.
    pub(super) fn orphan_heard(&self) -> Option<Drain> {
        if self.hold.is_paused() {
            return None;
        }
        match self.phase {
            Phase::Off | Phase::Blocked | Phase::Live(_) => None,
            _ => self.orphan,
        }
    }

    /// Applies `event` to the orphan drain, if it concerns it. Returns
    /// whether the event was only the orphan's (its closure), so that the
    /// phase sees a tick instead.
    pub(super) fn orphan_event(&mut self, event: MachineEvent, now: Timestamp) -> bool {
        let Some(drain) = self.orphan.as_mut() else {
            return false;
        };
        match event {
            MachineEvent::AudibleOutput(id) if id == drain.session => {
                drain.heard(now);
                false
            }
            MachineEvent::GoAway(id, time_left) if id == drain.session => {
                drain.deadline = drain.deadline.min(now + time_left);
                false
            }
            MachineEvent::SessionClosed(id, _) if id == drain.session => {
                self.orphan = None;
                true
            }
            _ => false,
        }
    }

    /// After a transition: a live phase without a drain takes the orphan
    /// back; off, blocked or paused, it is closed; otherwise it is closed
    /// once done.
    pub(super) fn settle_orphan(&mut self, now: Timestamp, out: &mut Vec<Action>) {
        let Some(drain) = self.orphan else {
            return;
        };
        let policy = self.policy;
        match &mut self.phase {
            _ if self.hold.is_paused() => {
                self.orphan = None;
                if drain.feeding {
                    out.push(Action::EndAudioStream(drain.session));
                }
                self.close(drain.session, now, out);
            }
            Phase::Live(live) if live.drain.is_none() => {
                live.drain = Some(drain);
                self.orphan = None;
            }
            Phase::Off | Phase::Blocked => {
                self.orphan = None;
                self.close(drain.session, now, out);
            }
            _ if drain.done(&policy, now) => {
                self.orphan = None;
                if drain.feeding {
                    out.push(Action::EndAudioStream(drain.session));
                }
                self.close(drain.session, now, out);
            }
            _ => {}
        }
    }
}
