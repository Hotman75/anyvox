//! Which API keys are stored and which one is in use. Never the keys.

use crate::config::key_slot::KeySlot;

/// Presence of each key and the slot connections use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApiKeysSnapshot {
    /// Whether a free-tier key is stored.
    pub free: bool,
    /// Whether a paid-tier key is stored.
    pub paid: bool,
    /// Slot the next connection uses.
    pub active: KeySlot,
}

impl ApiKeysSnapshot {
    /// Whether `slot` holds a key.
    pub fn has(&self, slot: KeySlot) -> bool {
        match slot {
            KeySlot::Free => self.free,
            KeySlot::Paid => self.paid,
        }
    }

    /// Records whether `slot` holds a key.
    pub fn set(&mut self, slot: KeySlot, present: bool) {
        match slot {
            KeySlot::Free => self.free = present,
            KeySlot::Paid => self.paid = present,
        }
    }

    /// Whether the slot in use holds a key.
    pub fn active_present(&self) -> bool {
        self.has(self.active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_follows_the_active_slot() {
        let mut keys = ApiKeysSnapshot::default();
        assert!(!keys.active_present());
        keys.set(KeySlot::Paid, true);
        assert!(keys.has(KeySlot::Paid) && !keys.has(KeySlot::Free));
        assert!(!keys.active_present());
        keys.active = KeySlot::Paid;
        assert!(keys.active_present());
    }
}
