//! Credential store holding one API key per [`KeySlot`].

use crate::config::key_slot::KeySlot;
use crate::error::ErrorCode;
use crate::ports::secrets::ApiKey;

/// Credential store with a free and a paid key. Connections never read it
/// directly: they go through [`ActiveKeyStore`](crate::ports::active_key::ActiveKeyStore),
/// the single-key view of the slot in use.
pub trait KeyVault: Send + Sync {
    /// Reads the key stored in `slot`, if any.
    fn load_key(&self, slot: KeySlot) -> Result<Option<ApiKey>, ErrorCode>;

    /// Stores `key` in `slot`, replacing any previous one.
    fn save_key(&self, slot: KeySlot, key: &ApiKey) -> Result<(), ErrorCode>;

    /// Removes the key of `slot`; succeeds if none is stored.
    fn delete_key(&self, slot: KeySlot) -> Result<(), ErrorCode>;

    /// Whether `slot` holds a key.
    fn has_key(&self, slot: KeySlot) -> Result<bool, ErrorCode> {
        Ok(self.load_key(slot)?.is_some())
    }
}
