//! In-memory credential store, for tests and local fakes.

use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::active_key::ActiveKeyCell;
use anyvox_core::ports::key_vault::KeyVault;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};

use crate::shared::Shared;

#[derive(Debug, Default)]
struct State {
    /// Free-tier key, kept as an [`ApiKey`] so it is wiped when replaced.
    free: Option<ApiKey>,
    /// Paid-tier key, likewise.
    paid: Option<ApiKey>,
    /// Error every call fails with, when set.
    failure: Option<ErrorCode>,
    /// Error the calls on the free slot fail with, when set.
    free_failure: Option<ErrorCode>,
    /// Error the calls on the paid slot fail with, when set.
    paid_failure: Option<ErrorCode>,
    /// Cell read at each deletion, when watched.
    watched_cell: Option<ActiveKeyCell>,
    /// Slot the watched cell held at each deletion, oldest first.
    active_at_deletes: Vec<KeySlot>,
}

impl State {
    fn slot(&mut self, slot: KeySlot) -> &mut Option<ApiKey> {
        match slot {
            KeySlot::Free => &mut self.free,
            KeySlot::Paid => &mut self.paid,
        }
    }

    fn check(&self, slot: KeySlot) -> Result<(), ErrorCode> {
        let own = match slot {
            KeySlot::Free => self.free_failure,
            KeySlot::Paid => self.paid_failure,
        };
        self.failure.or(own).map_or(Ok(()), Err)
    }
}

/// [`KeyVault`] holding both keys in memory. As a [`SecretStore`], it is the
/// free slot. Clones share the store.
#[derive(Clone, Debug, Default)]
pub struct MemorySecretStore {
    shared: Shared<State>,
}

impl MemorySecretStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// A store already holding `key` in the free slot; `None` if the key is
    /// not acceptable.
    pub fn with_key(key: &str) -> Option<Self> {
        let store = Self::new();
        store.shared.lock().free = Some(ApiKey::new(key)?);
        Some(store)
    }

    /// A store already holding the given keys; `None` if one is not
    /// acceptable.
    pub fn with_keys(free: Option<&str>, paid: Option<&str>) -> Option<Self> {
        let store = Self::new();
        {
            let mut state = store.shared.lock();
            if let Some(key) = free {
                state.free = Some(ApiKey::new(key)?);
            }
            if let Some(key) = paid {
                state.paid = Some(ApiKey::new(key)?);
            }
        }
        Some(store)
    }

    /// Makes every call fail with `code` (or work again with `None`).
    pub fn set_failure(&self, code: Option<ErrorCode>) {
        self.shared.lock().failure = code;
    }

    /// Makes the calls on `slot` alone fail with `code` (or work again
    /// with `None`).
    pub fn set_slot_failure(&self, slot: KeySlot, code: Option<ErrorCode>) {
        let mut state = self.shared.lock();
        match slot {
            KeySlot::Free => state.free_failure = code,
            KeySlot::Paid => state.paid_failure = code,
        }
    }

    /// Records, at each deletion from now on, the slot `cell` holds: tells
    /// whether connections still pointed at a slot being emptied.
    pub fn watch_active_at_deletes(&self, cell: ActiveKeyCell) {
        self.shared.lock().watched_cell = Some(cell);
    }

    /// Slot the watched cell held at each deletion, oldest first.
    pub fn active_at_deletes(&self) -> Vec<KeySlot> {
        self.shared.lock().active_at_deletes.clone()
    }
}

impl KeyVault for MemorySecretStore {
    fn load_key(&self, slot: KeySlot) -> Result<Option<ApiKey>, ErrorCode> {
        let mut state = self.shared.lock();
        state.check(slot)?;
        Ok(state
            .slot(slot)
            .as_ref()
            .and_then(|key| ApiKey::new(key.expose())))
    }

    fn save_key(&self, slot: KeySlot, key: &ApiKey) -> Result<(), ErrorCode> {
        let mut state = self.shared.lock();
        state.check(slot)?;
        *state.slot(slot) = ApiKey::new(key.expose());
        Ok(())
    }

    fn delete_key(&self, slot: KeySlot) -> Result<(), ErrorCode> {
        let mut state = self.shared.lock();
        if let Some(active) = state.watched_cell.as_ref().map(ActiveKeyCell::get) {
            state.active_at_deletes.push(active);
        }
        state.check(slot)?;
        *state.slot(slot) = None;
        Ok(())
    }
}

impl SecretStore for MemorySecretStore {
    fn load_api_key(&self) -> Result<Option<ApiKey>, ErrorCode> {
        self.load_key(KeySlot::Free)
    }

    fn save_api_key(&self, key: &ApiKey) -> Result<(), ErrorCode> {
        self.save_key(KeySlot::Free, key)
    }

    fn delete_api_key(&self) -> Result<(), ErrorCode> {
        self.delete_key(KeySlot::Free)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_failure() {
        let store = MemorySecretStore::new();
        assert!(!store.has_api_key().unwrap());
        store
            .save_api_key(&ApiKey::new("test-key").unwrap())
            .unwrap();
        assert_eq!(store.load_api_key().unwrap().unwrap().expose(), "test-key");
        store.set_failure(Some(ErrorCode::SecretStoreUnavailable));
        assert_eq!(store.has_api_key(), Err(ErrorCode::SecretStoreUnavailable));
        store.set_failure(None);
        store.delete_api_key().unwrap();
        assert!(!store.has_api_key().unwrap());
        assert!(MemorySecretStore::with_key(" ").is_none());
    }

    #[test]
    fn slots_are_apart() {
        let store = MemorySecretStore::with_keys(None, Some("paid-key")).unwrap();
        assert!(!store.has_key(KeySlot::Free).unwrap());
        assert_eq!(
            store.load_key(KeySlot::Paid).unwrap().unwrap().expose(),
            "paid-key"
        );
        store
            .save_key(KeySlot::Free, &ApiKey::new("free-key").unwrap())
            .unwrap();
        assert_eq!(store.load_api_key().unwrap().unwrap().expose(), "free-key");
        store.delete_key(KeySlot::Paid).unwrap();
        assert!(!store.has_key(KeySlot::Paid).unwrap());
        assert!(store.has_key(KeySlot::Free).unwrap());
        assert!(MemorySecretStore::with_keys(Some("ok"), Some("\n")).is_none());
    }

    #[test]
    fn one_slot_can_fail_alone() {
        let store = MemorySecretStore::with_keys(Some("free-key"), Some("paid-key")).unwrap();
        store.set_slot_failure(KeySlot::Paid, Some(ErrorCode::SecretStoreUnavailable));
        assert_eq!(
            store.has_key(KeySlot::Paid),
            Err(ErrorCode::SecretStoreUnavailable)
        );
        assert!(store.has_key(KeySlot::Free).unwrap());
        store.set_slot_failure(KeySlot::Paid, None);
        assert!(store.has_key(KeySlot::Paid).unwrap());
    }
}
