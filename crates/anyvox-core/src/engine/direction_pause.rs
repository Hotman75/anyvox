//! The user's pause of one direction (an aside during a call): the
//! supervisor stops sending and playing new translation while keeping its
//! sessions open, and no latency is measured for speech in the aside.

use crate::engine::direction::{Events, OutboundDirection};

impl OutboundDirection {
    /// Pauses or resumes translation for this direction. Kept across a
    /// change of supervisor (languages, mode) and of on and off, until
    /// resumed.
    pub fn set_paused(&mut self, paused: bool, events: &mut Events) {
        if paused == self.paused {
            return;
        }
        self.paused = paused;
        // Speech of the aside is never translated: nothing to measure.
        self.latency.cancel();
        if let Some(supervisor) = self.supervisor.as_mut() {
            if paused {
                supervisor.pause();
            } else {
                supervisor.resume();
            }
        }
        self.settle(events);
    }

    /// Whether translation is paused for this direction.
    pub fn is_paused(&self) -> bool {
        self.paused
    }
}
