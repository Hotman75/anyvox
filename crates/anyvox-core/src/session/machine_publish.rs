//! Effects published after each transition of [`Machine`]: where outgoing
//! audio goes, whose translation plays, what the direction outputs, and the
//! use of the shared renewal slot.

use super::{Machine, Phase, Slot};
use crate::api::snapshot::OutputRoute;
use crate::ports::clock::Timestamp;
use crate::session::action::{Action, PlayRoute, SendRoute};

impl Machine {
    /// Emits route, playback, output and slot changes after a transition.
    pub(super) fn publish(&mut self, now: Timestamp, out: &mut Vec<Action>) {
        if !self.waits_for_session() {
            self.waiting_since = None;
            self.hold.opening_settled();
        }
        self.settle_slot(now, out);

        let paused = self.hold.is_paused();
        let route = match self.phase {
            // Nothing goes to the service while paused, not even held.
            _ if paused => SendRoute::Discard,
            // Resumed while opening: the end of the aside is not held.
            _ if self.hold.quiet_opening() => SendRoute::Discard,
            _ if self.waits_for_session() => SendRoute::Hold,
            Phase::Live(live) if live.sending => SendRoute::Send(live.main.session),
            _ => SendRoute::Discard,
        };
        self.set_route(route, out);

        let play = match self.phase {
            // Paused, no new translation is played; what is already
            // queued finishes.
            _ if paused => PlayRoute::default(),
            Phase::Live(live) => match live.drain {
                Some(drain) => PlayRoute {
                    current: Some(drain.session),
                    next: Some(live.main.session),
                },
                None => PlayRoute {
                    current: Some(live.main.session),
                    next: None,
                },
            },
            // A replaced session finishing after its replacement was lost
            // is still heard while the direction waits for a new session.
            _ => PlayRoute {
                current: self.orphan_heard().map(|drain| drain.session),
                next: None,
            },
        };
        if play != self.play {
            self.play = play;
            out.push(Action::Play(play));
        }

        let output = match self.phase {
            Phase::Off => OutputRoute::Original,
            // Paused, the queued translation finishes, then silence: the
            // original voice never goes out, even blocked.
            Phase::Live(_) if paused => OutputRoute::Translation,
            _ if paused => OutputRoute::Silence,
            Phase::Blocked => OutputRoute::Original,
            _ if self.orphan_heard().is_some() => OutputRoute::Translation,
            Phase::Dormant => OutputRoute::Silence,
            Phase::AwaitingRoom | Phase::Connecting { .. } | Phase::Backoff { .. } => {
                let since = self.waiting_since.unwrap_or(now);
                if now >= since + self.policy.connect_silence {
                    OutputRoute::Original
                } else {
                    OutputRoute::Silence
                }
            }
            Phase::Live(_) => OutputRoute::Translation,
        };
        if output != self.output {
            self.output = output;
            out.push(Action::Output(output));
        }
    }

    /// Whether the direction waits for a session (audio is held).
    pub(super) fn waits_for_session(&self) -> bool {
        matches!(
            self.phase,
            Phase::AwaitingRoom | Phase::Connecting { .. } | Phase::Backoff { .. }
        )
    }

    /// Requests, keeps or gives back the shared renewal slot as needed: it
    /// is held while the direction uses more than one session (closing
    /// ones included), and wanted for a renewal or a session awaiting room.
    fn settle_slot(&mut self, now: Timestamp, out: &mut Vec<Action>) {
        let holding = self.sessions_in_use() > 1;
        let wanting = match self.phase {
            // Paused, a session due for renewal is closed, not replaced.
            Phase::Live(live) => {
                !self.hold.is_paused() && live.wish.is_some_and(|wish| now >= wish.not_before)
            }
            Phase::AwaitingRoom => true,
            _ => false,
        };
        match self.slot {
            Slot::Free if wanting || holding => {
                self.slot = Slot::Requested;
                out.push(Action::RequestRenewalSlot);
            }
            Slot::Requested | Slot::Held if !wanting && !holding => {
                self.slot = Slot::Free;
                out.push(Action::ReleaseRenewalSlot);
            }
            _ => {}
        }
    }

    pub(super) fn set_route(&mut self, route: SendRoute, out: &mut Vec<Action>) {
        if route != self.route {
            self.route = route;
            out.push(Action::Route(route));
        }
    }
}
