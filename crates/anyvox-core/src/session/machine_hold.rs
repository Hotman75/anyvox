//! The user's pause in [`Machine`] (an aside during a call).
//!
//! Paused, nothing is sent to the service in any phase, no new translation
//! is played (what was already queued finishes), and the direction outputs
//! silence instead of the original voice. A stream still open is ended at
//! once; the session itself stays open, so that the next speech after
//! [`MachineEvent::Resume`] goes out at once. Nothing is sent to keep it
//! open: after [`Policy::idle_close`] without audio it is closed as any
//! idle session, without an error, and the next speech opens a new one.
//!
//! Speech during the pause is ignored, and so is speech still going on when
//! the pause ends (the end of an aside is not translated): the next speech
//! start is. If the pause cut a phrase whose translation may still be
//! coming, the sessions are closed on resume rather than playing its end.
//!
//! Paused, the service's own ends never count as failures: a lost or
//! refused session (network, timeout) leaves the direction dormant without
//! an error, and a session due for renewal is closed rather than replaced
//! (see `machine_renewal.rs`), the next speech after the resume opening a
//! new one.
//!
//! [`Policy::idle_close`]: crate::session::policy::Policy::idle_close

use super::{Machine, Phase};
use crate::ports::clock::Timestamp;
use crate::session::action::Action;
use crate::session::event::MachineEvent;

impl Machine {
    /// Whether the user paused this direction.
    pub fn is_paused(&self) -> bool {
        self.hold.is_paused()
    }

    /// Applies the pause events, and hides speech from the phases while
    /// paused. Returns the event the phases see.
    pub(super) fn hold_event(
        &mut self,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> MachineEvent {
        match event {
            MachineEvent::Pause => {
                if !self.hold.is_paused() {
                    self.pause(now, out);
                }
                MachineEvent::Tick
            }
            MachineEvent::Resume => {
                if self.hold.is_paused() {
                    self.resume(now, out);
                }
                MachineEvent::Tick
            }
            MachineEvent::SpeechStarted | MachineEvent::SpeechEnded if self.hold.is_paused() => {
                MachineEvent::Tick
            }
            MachineEvent::SpeechStarted => {
                // The first speech after the resume: held for the session
                // opening, as usual.
                self.hold.opening_settled();
                event
            }
            MachineEvent::AudibleOutput(_) if self.hold.is_paused() => {
                self.hold.heard(now);
                event
            }
            _ => event,
        }
    }

    fn pause(&mut self, now: Timestamp, out: &mut Vec<Action>) {
        self.hold.start(now);
        // Speech in progress counts as ended now: its tail is not sent.
        self.speech.end(now);
        self.phase = match self.phase {
            Phase::Live(mut live) => {
                if live.sending {
                    out.push(Action::EndAudioStream(live.main.session));
                    live.sending = false;
                    live.idle_since = now;
                    live.last_sent = now;
                    live.flush_until = None;
                    self.hold.cut(now);
                }
                // A replaced session finishing its translation would only
                // be heard after the pause: it is closed now.
                if let Some(drain) = live.drain.take() {
                    if drain.feeding {
                        out.push(Action::EndAudioStream(drain.session));
                    }
                    self.close(drain.session, now, out);
                }
                Phase::Live(live)
            }
            // Nothing is waiting to be sent any more.
            Phase::AwaitingRoom => Phase::Dormant,
            // A session opening is kept: ready, it waits for speech. A
            // backoff is kept too, its delay still counting: the pause does
            // not wipe out the failures.
            phase => phase,
        };
    }

    fn resume(&mut self, now: Timestamp, out: &mut Vec<Action>) {
        if let Phase::Live(live) = self.phase
            && self.hold.cut_phrase_pending(&self.policy, now)
        {
            // The rest of the interrupted phrase would be played: the next
            // speech opens a new session instead.
            self.close_all(&live, now, out);
            self.phase = Phase::Dormant;
        }
        // A session still opening (or awaited) gets nothing of what is
        // heard from now on until the next speech: the end of the aside.
        self.hold.end(self.waits_for_session());
        // Counts as switching on again: continuous sending opens its
        // stream at once, as after `Enable`.
        if self.enabled_at.is_some() {
            self.enabled_at = Some(now);
        }
    }
}
