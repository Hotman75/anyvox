//! In-memory credential store, for tests and local fakes.

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};

use crate::shared::Shared;

#[derive(Debug, Default)]
struct State {
    /// Stored key, kept as an [`ApiKey`] so it is wiped when replaced.
    key: Option<ApiKey>,
    /// Error every call fails with, when set.
    failure: Option<ErrorCode>,
}

/// [`SecretStore`] holding the key in memory. Clones share the store.
#[derive(Clone, Debug, Default)]
pub struct MemorySecretStore {
    shared: Shared<State>,
}

impl MemorySecretStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// A store already holding `key`; `None` if the key is not acceptable.
    pub fn with_key(key: &str) -> Option<Self> {
        let store = Self::new();
        store.shared.lock().key = Some(ApiKey::new(key)?);
        Some(store)
    }

    /// Makes every call fail with `code` (or work again with `None`).
    pub fn set_failure(&self, code: Option<ErrorCode>) {
        self.shared.lock().failure = code;
    }

    fn check(state: &State) -> Result<(), ErrorCode> {
        state.failure.map_or(Ok(()), Err)
    }
}

impl SecretStore for MemorySecretStore {
    fn load_api_key(&self) -> Result<Option<ApiKey>, ErrorCode> {
        let state = self.shared.lock();
        Self::check(&state)?;
        Ok(state.key.as_ref().and_then(|key| ApiKey::new(key.expose())))
    }

    fn save_api_key(&self, key: &ApiKey) -> Result<(), ErrorCode> {
        let mut state = self.shared.lock();
        Self::check(&state)?;
        state.key = ApiKey::new(key.expose());
        Ok(())
    }

    fn delete_api_key(&self) -> Result<(), ErrorCode> {
        let mut state = self.shared.lock();
        Self::check(&state)?;
        state.key = None;
        Ok(())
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
}
