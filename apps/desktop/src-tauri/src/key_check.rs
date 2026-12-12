//! Checks a candidate API key against the service before it is stored.
//!
//! The candidate lives in a one-key, in-memory [`SecretStore`] that the
//! voice catalog reads, so the stored key (if any) is never touched until
//! the candidate is accepted. The key is never logged nor returned.

use std::sync::{Arc, Mutex, PoisonError};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};
use anyvox_core::ports::voice_catalog::VoiceCatalog;

/// Holds the candidate key while it is checked.
struct CandidateKey(Mutex<Option<ApiKey>>);

impl CandidateKey {
    fn take(&self) -> Option<ApiKey> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl SecretStore for CandidateKey {
    fn load_api_key(&self) -> Result<Option<ApiKey>, ErrorCode> {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // A wiped copy: `ApiKey` has no `Clone` on purpose.
        Ok(held
            .as_ref()
            .and_then(|key| ApiKey::new(key.expose().to_owned())))
    }

    fn save_api_key(&self, _key: &ApiKey) -> Result<(), ErrorCode> {
        Err(ErrorCode::SecretStoreUnavailable)
    }

    fn delete_api_key(&self) -> Result<(), ErrorCode> {
        Err(ErrorCode::SecretStoreUnavailable)
    }
}

/// Asks the catalog built by `catalog_for` (over the candidate) to check
/// the key (one page of voices for the real service). Returns the key when the service accepts it, the error code
/// otherwise (`api_key_rejected`, `network`, `quota_exceeded`…). Blocking.
pub fn verify<C, F>(key: ApiKey, catalog_for: F) -> Result<ApiKey, ErrorCode>
where
    C: VoiceCatalog,
    F: FnOnce(Arc<dyn SecretStore>) -> C,
{
    let candidate = Arc::new(CandidateKey(Mutex::new(Some(key))));
    let catalog = catalog_for(candidate.clone());
    let answer = catalog.check_key();
    drop(catalog);
    answer?;
    candidate.take().ok_or(ErrorCode::ApiKeyMissing)
}

#[cfg(test)]
mod tests {
    use anyvox_core::config::voices::VoiceName;

    use super::*;

    /// Accepts one key, like the service would.
    struct OneKeyCatalog {
        secrets: Arc<dyn SecretStore>,
        accepted: &'static str,
    }

    impl VoiceCatalog for OneKeyCatalog {
        fn list_prebuilt(&self) -> Result<Vec<VoiceName>, ErrorCode> {
            match self.secrets.load_api_key()? {
                Some(key) if key.expose() == self.accepted => Ok(Vec::new()),
                Some(_) => Err(ErrorCode::ApiKeyRejected),
                None => Err(ErrorCode::ApiKeyMissing),
            }
        }
    }

    fn catalog(accepted: &'static str) -> impl FnOnce(Arc<dyn SecretStore>) -> OneKeyCatalog {
        move |secrets| OneKeyCatalog { secrets, accepted }
    }

    #[test]
    fn an_accepted_key_comes_back_for_storage() {
        let key = ApiKey::new("good-key").unwrap();
        let kept = verify(key, catalog("good-key")).unwrap();
        assert_eq!(kept.expose(), "good-key");
    }

    #[test]
    fn a_refused_key_gives_its_code() {
        let key = ApiKey::new("bad-key").unwrap();
        let refused = verify(key, catalog("good-key")).err();
        assert_eq!(refused, Some(ErrorCode::ApiKeyRejected));
    }

    #[test]
    fn the_candidate_store_never_saves() {
        let store = CandidateKey(Mutex::new(None));
        let key = ApiKey::new("k").unwrap();
        assert_eq!(
            store.save_api_key(&key),
            Err(ErrorCode::SecretStoreUnavailable)
        );
        assert_eq!(store.load_api_key().map(|k| k.is_none()), Ok(true));
    }
}
