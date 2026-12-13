//! The key in use: a [`SecretStore`] view of the active slot of a
//! [`KeyVault`]. The engine moves the active slot; whoever opens a
//! connection reads the key through this view, so a switch applies from the
//! next connection.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::config::key_slot::KeySlot;
use crate::error::ErrorCode;
use crate::ports::key_vault::KeyVault;
use crate::ports::secrets::{ApiKey, SecretStore};

/// Active slot, shared between the engine (which sets it) and the
/// [`ActiveKeyStore`] (which reads it). Clones share the cell.
#[derive(Clone, Debug, Default)]
pub struct ActiveKeyCell(Arc<AtomicU8>);

impl ActiveKeyCell {
    /// A cell on `slot`.
    pub fn new(slot: KeySlot) -> Self {
        let cell = Self::default();
        cell.set(slot);
        cell
    }

    /// Slot in use.
    pub fn get(&self) -> KeySlot {
        match self.0.load(Ordering::Acquire) {
            1 => KeySlot::Paid,
            _ => KeySlot::Free,
        }
    }

    /// Uses `slot` from now on.
    pub fn set(&self, slot: KeySlot) {
        let value = match slot {
            KeySlot::Free => 0,
            KeySlot::Paid => 1,
        };
        self.0.store(value, Ordering::Release);
    }
}

/// [`SecretStore`] reading and writing the active slot of a [`KeyVault`].
#[derive(Clone)]
pub struct ActiveKeyStore {
    vault: Arc<dyn KeyVault>,
    active: ActiveKeyCell,
}

impl ActiveKeyStore {
    /// View of `vault` through the slot held by `active`.
    pub fn new(vault: Arc<dyn KeyVault>, active: ActiveKeyCell) -> Self {
        Self { vault, active }
    }
}

impl fmt::Debug for ActiveKeyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActiveKeyStore")
            .field("active", &self.active.get())
            .finish_non_exhaustive()
    }
}

impl SecretStore for ActiveKeyStore {
    fn load_api_key(&self) -> Result<Option<ApiKey>, ErrorCode> {
        self.vault.load_key(self.active.get())
    }

    fn save_api_key(&self, key: &ApiKey) -> Result<(), ErrorCode> {
        self.vault.save_key(self.active.get(), key)
    }

    fn delete_api_key(&self) -> Result<(), ErrorCode> {
        self.vault.delete_key(self.active.get())
    }

    fn has_api_key(&self) -> Result<bool, ErrorCode> {
        self.vault.has_key(self.active.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Two-slot vault holding plain strings.
    #[derive(Default)]
    struct TwoSlots(Mutex<[Option<String>; 2]>);

    fn index(slot: KeySlot) -> usize {
        match slot {
            KeySlot::Free => 0,
            KeySlot::Paid => 1,
        }
    }

    impl KeyVault for TwoSlots {
        fn load_key(&self, slot: KeySlot) -> Result<Option<ApiKey>, ErrorCode> {
            Ok(self.0.lock().unwrap()[index(slot)]
                .clone()
                .and_then(ApiKey::new))
        }

        fn save_key(&self, slot: KeySlot, key: &ApiKey) -> Result<(), ErrorCode> {
            self.0.lock().unwrap()[index(slot)] = Some(key.expose().to_owned());
            Ok(())
        }

        fn delete_key(&self, slot: KeySlot) -> Result<(), ErrorCode> {
            self.0.lock().unwrap()[index(slot)] = None;
            Ok(())
        }
    }

    #[test]
    fn cell_starts_free_and_is_shared() {
        let cell = ActiveKeyCell::default();
        assert_eq!(cell.get(), KeySlot::Free);
        let clone = cell.clone();
        clone.set(KeySlot::Paid);
        assert_eq!(cell.get(), KeySlot::Paid);
        assert_eq!(ActiveKeyCell::new(KeySlot::Paid).get(), KeySlot::Paid);
    }

    #[test]
    fn the_view_follows_the_active_slot() {
        let vault = Arc::new(TwoSlots::default());
        vault
            .save_key(KeySlot::Free, &ApiKey::new("free-key").unwrap())
            .unwrap();
        let cell = ActiveKeyCell::default();
        let view = ActiveKeyStore::new(vault.clone(), cell.clone());
        assert_eq!(view.load_api_key().unwrap().unwrap().expose(), "free-key");

        cell.set(KeySlot::Paid);
        assert!(!view.has_api_key().unwrap());
        view.save_api_key(&ApiKey::new("paid-key").unwrap())
            .unwrap();
        assert_eq!(
            vault.load_key(KeySlot::Paid).unwrap().unwrap().expose(),
            "paid-key"
        );
        view.delete_api_key().unwrap();
        assert!(!vault.has_key(KeySlot::Paid).unwrap());
        assert!(vault.has_key(KeySlot::Free).unwrap(), "other slot kept");
        assert!(!format!("{view:?}").contains("key-"));
    }
}
