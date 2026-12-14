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
        }
        self.settle_slot(now, out);

        let route = match self.phase {
            _ if self.waits_for_session() => SendRoute::Hold,
            Phase::Live(live) if live.sending => SendRoute::Send(live.main.session),
            _ => SendRoute::Discard,
        };
        self.set_route(route, out);

        let play = match self.phase {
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
            Phase::Off | Phase::Warm { .. } | Phase::Blocked => OutputRoute::Original,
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
            Phase::Live(live) => live.wish.is_some_and(|wish| now >= wish.not_before),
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
