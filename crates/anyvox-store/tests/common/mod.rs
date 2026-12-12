//! Helpers shared by the integration tests: a throwaway credential name and
//! data folder, both removed when dropped.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use anyvox_core::ports::secrets::SecretStore;
use anyvox_store::{CredentialSecretStore, DataDir};

/// Prefix of every credential created by tests; never a development or
/// production name.
const TEST_PREFIX: &str = "anyvox-test/";

fn unique(label: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    format!("{label}-{}-{nanos}", std::process::id())
}

/// Credential store on a dedicated test credential, deleted on drop.
pub struct TestCredential {
    pub store: CredentialSecretStore,
}

impl TestCredential {
    pub fn new(label: &str) -> Self {
        let target = format!("{TEST_PREFIX}{}", unique(label));
        assert!(target.starts_with(TEST_PREFIX) && !target.starts_with("anyvox-dev/"));
        Self {
            store: CredentialSecretStore::with_target(target),
        }
    }
}

impl Drop for TestCredential {
    fn drop(&mut self) {
        let _ = self.store.delete_api_key();
    }
}

/// Empty data folder under the temp directory, removed on drop.
pub struct TestDataDir {
    pub dir: DataDir,
}

impl TestDataDir {
    pub fn new(label: &str) -> Self {
        let root: PathBuf = std::env::temp_dir().join(unique(&format!("anyvox-store-{label}")));
        Self {
            dir: DataDir::at(root),
        }
    }
}

impl Drop for TestDataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.dir.root());
    }
}
