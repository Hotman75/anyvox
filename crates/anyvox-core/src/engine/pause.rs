//! The user's pause of translation (an aside during a call), distinct from
//! the stop: while translation is on, both directions stop sending and
//! playing new translation but keep their sessions open, so that resuming
//! is immediate; the listened application is set back to its own level
//! meanwhile, and lowered again by the usual rules once resumed. A long
//! pause closes the sessions like any idle time (see
//! [`INACTIVITY_CLOSE`](crate::session::policy::INACTIVITY_CLOSE)), the
//! pause going on. Switching translation off ends the pause.

use crate::api::event::EngineEvent;
use crate::engine::engine::Engine;

impl Engine {
    /// Whether translation is paused.
    pub(super) fn is_paused(&self) -> bool {
        self.snapshot.translation_paused
    }

    /// Pauses or resumes translation; a pause is ignored while translation
    /// is off.
    pub(super) fn set_paused(&mut self, paused: bool) {
        let paused = paused && self.toggle.is_on();
        if paused == self.is_paused() {
            return;
        }
        self.snapshot.translation_paused = paused;
        self.outbound.set_paused(paused, &mut self.events);
        self.inbound.set_paused(paused, &mut self.events);
        if paused {
            self.restore_listen_volume();
        }
        self.mark_changed();
        self.events
            .push_back(EngineEvent::TranslationPausedChanged(paused));
    }
}
