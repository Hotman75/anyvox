//! Publishes what became of the saved usage, and lets the user close the
//! message about a reset.

use crate::api::event::EngineEvent;
use crate::api::saved_usage::SavedUsage;
use crate::engine::engine::Engine;

impl Engine {
    /// Publishes `state` if it is new.
    pub(super) fn set_saved_usage(&mut self, state: SavedUsage) {
        if state == self.snapshot.saved_usage {
            return;
        }
        self.snapshot.saved_usage = state;
        self.changed = true;
        self.events.push_back(EngineEvent::SavedUsageChanged(state));
    }

    /// The user has read that the usage was reset. Usage still unread stays
    /// told: it goes by itself.
    pub(super) fn dismiss_usage_reset(&mut self) {
        if self.snapshot.saved_usage == SavedUsage::Reset {
            self.set_saved_usage(SavedUsage::Read);
        }
    }
}
