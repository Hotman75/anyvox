//! Which API keys are stored when the engine starts, and which slot it
//! uses then.
//!
//! A slot that cannot be read is neither present nor absent: the engine
//! only falls back to the other slot when the saved one is known to be
//! empty, so a credential store that fails for a moment never moves the
//! user off their key.

use crate::api::api_keys::ApiKeysSnapshot;
use crate::api::event::EngineEvent;
use crate::config::key_slot::KeySlot;
use crate::engine::direction::Events;
use crate::engine::engine::Engine;
use crate::ports::key_vault::KeyVault;

/// What reading one slot gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reading {
    Present,
    Absent,
    Unreadable,
}

/// Key presence read at startup, slot by slot.
#[derive(Clone, Copy, Debug)]
pub(super) struct StartupKeys {
    free: Reading,
    paid: Reading,
    /// Slot saved in the settings.
    saved: KeySlot,
}

impl StartupKeys {
    fn reading(&self, slot: KeySlot) -> Reading {
        match slot {
            KeySlot::Free => self.free,
            KeySlot::Paid => self.paid,
        }
    }

    /// Presence as published: a slot that could not be read counts as
    /// empty.
    pub(super) fn snapshot(&self) -> ApiKeysSnapshot {
        let mut keys = ApiKeysSnapshot {
            active: self.saved,
            ..ApiKeysSnapshot::default()
        };
        for slot in KeySlot::ALL {
            keys.set(slot, self.reading(slot) == Reading::Present);
        }
        keys
    }

    /// The slot to use instead of the saved one: only when the saved one is
    /// known to be empty and the other holds a key.
    fn fallback(&self) -> Option<KeySlot> {
        let other = self.saved.other();
        (self.reading(self.saved) == Reading::Absent && self.reading(other) == Reading::Present)
            .then_some(other)
    }
}

/// Reads which slots hold a key, `saved` being the slot of the settings.
/// The first failure is reported.
pub(super) fn load_presence(
    vault: &dyn KeyVault,
    saved: KeySlot,
    events: &mut Events,
) -> StartupKeys {
    let mut reported = false;
    let mut read = |slot| match vault.has_key(slot) {
        Ok(true) => Reading::Present,
        Ok(false) => Reading::Absent,
        Err(code) => {
            if !reported {
                events.push_back(EngineEvent::Error {
                    direction: None,
                    code,
                });
                reported = true;
            }
            Reading::Unreadable
        }
    };
    let free = read(KeySlot::Free);
    let paid = read(KeySlot::Paid);
    StartupKeys { free, paid, saved }
}

impl Engine {
    /// Moves to the other slot when the saved one is known to be empty and
    /// the other holds a key. Saved in the settings only when `persist`:
    /// settings that could not be read must not be overwritten.
    pub(super) fn settle_startup_key(&mut self, startup: &StartupKeys, persist: bool) {
        if let Some(slot) = startup.fallback() {
            self.set_active_slot(slot, persist);
        }
    }
}
