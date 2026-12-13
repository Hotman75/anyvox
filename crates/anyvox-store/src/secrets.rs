//! API keys kept in the Windows Credential Manager, never in a file.
//!
//! Production uses the generic credentials [`PRODUCTION_TARGET`] (free-tier
//! key) and [`PRODUCTION_TARGET`] followed by [`PAID_SUFFIX`] (paid-tier
//! key); development and test credentials live under other names, so the
//! two never mix.

use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::key_vault::KeyVault;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};

use crate::credential_manager;

/// Credential name of the free-tier key used by the released application
/// (also where the single key of earlier versions lives).
pub const PRODUCTION_TARGET: &str = "anyvox/gemini-api-key";

/// Added to a credential name to get the paid-tier key's.
pub const PAID_SUFFIX: &str = "-paid";

/// User name recorded with the credential (informational only).
const CREDENTIAL_USER: &str = "anyvox";

/// [`KeyVault`] backed by two generic credentials of the Windows Credential
/// Manager, one per slot. Keys are stored as UTF-16 text, like `cmdkey
/// /generic` does. As a [`SecretStore`], it is the free slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialSecretStore {
    target: String,
    paid_target: String,
}

impl CredentialSecretStore {
    /// Store using the production credentials.
    pub fn production() -> Self {
        Self::with_target(PRODUCTION_TARGET)
    }

    /// Store using other credential names (development, tests): `target`
    /// for the free key, `target` followed by [`PAID_SUFFIX`] for the paid
    /// one.
    pub fn with_target(target: impl Into<String>) -> Self {
        let target = target.into();
        let paid_target = format!("{target}{PAID_SUFFIX}");
        Self {
            target,
            paid_target,
        }
    }

    /// Name of the free key's credential (not secret).
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Name of the credential holding the key of `slot` (not secret).
    pub fn target_for(&self, slot: KeySlot) -> &str {
        match slot {
            KeySlot::Free => &self.target,
            KeySlot::Paid => &self.paid_target,
        }
    }

    /// Deletes both keys; succeeds if none is stored. The first failure is
    /// returned after trying both.
    pub fn delete_all(&self) -> Result<(), ErrorCode> {
        let mut outcome = Ok(());
        for slot in KeySlot::ALL {
            if let Err(code) = self.delete_key(slot) {
                outcome = outcome.and(Err(code));
            }
        }
        outcome
    }
}

impl KeyVault for CredentialSecretStore {
    fn load_key(&self, slot: KeySlot) -> Result<Option<ApiKey>, ErrorCode> {
        let text = credential_manager::read(self.target_for(slot))
            .map_err(|_| ErrorCode::SecretStoreUnavailable)?;
        // A blank credential counts as no key; one that is not an acceptable
        // key is reported as rejected. ApiKey::parse wipes what it drops.
        match text.map(ApiKey::parse) {
            None | Some(Err(ErrorCode::ApiKeyMissing)) => Ok(None),
            Some(Ok(key)) => Ok(Some(key)),
            Some(Err(code)) => Err(code),
        }
    }

    fn save_key(&self, slot: KeySlot, key: &ApiKey) -> Result<(), ErrorCode> {
        credential_manager::write(self.target_for(slot), CREDENTIAL_USER, key.expose())
            .map_err(|_| ErrorCode::SecretStoreUnavailable)
    }

    fn delete_key(&self, slot: KeySlot) -> Result<(), ErrorCode> {
        credential_manager::delete(self.target_for(slot))
            .map_err(|_| ErrorCode::SecretStoreUnavailable)
    }
}

impl SecretStore for CredentialSecretStore {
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
    fn production_target_is_not_a_development_one() {
        assert_eq!(
            CredentialSecretStore::production().target(),
            PRODUCTION_TARGET
        );
        assert!(!PRODUCTION_TARGET.starts_with("anyvox-dev/"));
    }

    #[test]
    fn free_keeps_the_earlier_credential_and_paid_has_its_own() {
        let store = CredentialSecretStore::production();
        assert_eq!(store.target_for(KeySlot::Free), "anyvox/gemini-api-key");
        assert_eq!(
            store.target_for(KeySlot::Paid),
            "anyvox/gemini-api-key-paid"
        );
        let test = CredentialSecretStore::with_target("anyvox-test/x");
        assert_eq!(test.target_for(KeySlot::Paid), "anyvox-test/x-paid");
        assert_eq!(test.target(), test.target_for(KeySlot::Free));
    }
}
