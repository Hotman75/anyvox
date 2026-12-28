//! How the [`Supervisor`] carries out each action of its state machine.

use crate::session::action::{Action, SendRoute};
use crate::session::close_reason::CloseReason;
use crate::session::event::MachineEvent;
use crate::session::open_session::OpenSession;
use crate::session::supervisor::{SlotUse, Supervisor, SupervisorOutput};

impl Supervisor {
    /// Carries out `action`; returns the event it leads to at once, if any.
    pub(super) fn execute(&mut self, action: Action) -> Option<MachineEvent> {
        match action {
            Action::Open(id) => {
                let mut pair = self.connector.open(&self.config);
                pair.rx.set_notify(self.notify.clone());
                self.sessions.push(OpenSession::new(id, pair));
            }
            Action::Close(id) => match self.session_mut(id) {
                Some(session) => session.close(),
                // Already gone: its closure is confirmed at once.
                None => return Some(MachineEvent::SessionClosed(id, CloseReason::Local)),
            },
            Action::EndAudioStream(id) => {
                if self.session_mut(id).is_some() {
                    let now = self.clock.now();
                    self.stream_ends.ended(id, now);
                }
                if let Some(session) = self.session_mut(id) {
                    session.end_stream();
                }
            }
            Action::Route(SendRoute::Send(id)) => {
                // Speech resumed on this session: an end held back by a full
                // queue would cut the new speech short.
                if let Some(session) = self.session_mut(id) {
                    session.end_pending = false;
                }
            }
            Action::Route(_) => {}
            Action::Play(route) => {
                if self.playback.current() != route.current {
                    self.outputs
                        .push_back(SupervisorOutput::PlayedSessionChanged);
                }
                for fragment in self.text.set_route(route) {
                    self.outputs.push_back(SupervisorOutput::Text(fragment));
                }
                for samples in self.playback.set_route(route) {
                    self.outputs
                        .push_back(SupervisorOutput::Translated(samples));
                }
            }
            Action::Output(route) => self
                .outputs
                .push_back(SupervisorOutput::OutputChanged(route)),
            Action::ReportError(code) => self.outputs.push_back(SupervisorOutput::Error(code)),
            Action::RequestRenewalSlot => match self.gate.try_acquire() {
                Some(slot) => {
                    self.slot = SlotUse::Held { _slot: slot };
                    return Some(MachineEvent::RenewalSlotGranted);
                }
                None => self.slot = SlotUse::Waiting,
            },
            Action::ReleaseRenewalSlot => self.slot = SlotUse::None,
        }
        None
    }
}
