//! API key kept in the Windows Credential Manager, never in a file.
//!
//! Production uses the generic credential [`PRODUCTION_TARGET`]; development
//! and test credentials live under other names, so the two never mix.

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};

use crate::credential_manager;

/// Credential name used by the released application.
pub const PRODUCTION_TARGET: &str = "anyvox/gemini-api-key";

/// User name recorded with the credential (informational only).
const CREDENTIAL_USER: &str = "anyvox";

/// [`SecretStore`] backed by one generic credential of the Windows Credential
/// Manager. The key is stored as UTF-16 text, like `cmdkey /generic` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialSecretStore {
    target: String,
}

impl CredentialSecretStore {
    /// Store using the production credential [`PRODUCTION_TARGET`].
    pub fn production() -> Self {
        Self::with_target(PRODUCTION_TARGET)
    }

    /// Store using another credential name (development, tests).
    pub fn with_target(target: impl Into<String>) -> Self {
        Self {
            target: target.into(),
        }
    }

    /// Name of the credential (not secret).
    pub fn target(&self) -> &str {
        &self.target
    }
}

impl SecretStore for CredentialSecretStore {
    fn load_api_key(&self) -> Result<Option<ApiKey>, ErrorCode> {
        let text = credential_manager::read(&self.target)
            .map_err(|_| ErrorCode::SecretStoreUnavailable)?;
        // A blank credential counts as no key; one that is not an acceptable
        // key is reported as rejected. ApiKey::parse wipes what it drops.
        match text.map(ApiKey::parse) {
            None | Some(Err(ErrorCode::ApiKeyMissing)) => Ok(None),
            Some(Ok(key)) => Ok(Some(key)),
            Some(Err(code)) => Err(code),
        }
    }

    fn save_api_key(&self, key: &ApiKey) -> Result<(), ErrorCode> {
        credential_manager::write(&self.target, CREDENTIAL_USER, key.expose())
            .map_err(|_| ErrorCode::SecretStoreUnavailable)
    }

    fn delete_api_key(&self) -> Result<(), ErrorCode> {
        credential_manager::delete(&self.target).map_err(|_| ErrorCode::SecretStoreUnavailable)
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
}
