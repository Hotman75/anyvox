//! The API key in the Windows Credential Manager, on a dedicated test
//! credential (never a development or production one), cleaned up afterwards.

#[allow(dead_code)] // each test binary uses part of the helpers
mod common;

use anyvox_core::ports::secrets::{ApiKey, SecretStore};
use common::TestCredential;

#[test]
fn saves_loads_and_deletes_the_key() {
    let cred = TestCredential::new("round-trip");
    let store = &cred.store;

    assert!(store.load_api_key().unwrap().is_none());
    assert!(!store.has_api_key().unwrap());

    store
        .save_api_key(&ApiKey::new("test-key-AbC123_xyz").unwrap())
        .unwrap();
    assert_eq!(
        store.load_api_key().unwrap().unwrap().expose(),
        "test-key-AbC123_xyz"
    );
    assert!(store.has_api_key().unwrap());

    store
        .save_api_key(&ApiKey::new("test-key-replaced").unwrap())
        .unwrap();
    assert_eq!(
        store.load_api_key().unwrap().unwrap().expose(),
        "test-key-replaced"
    );

    store.delete_api_key().unwrap();
    assert!(store.load_api_key().unwrap().is_none());
    // Deleting a missing key succeeds.
    store.delete_api_key().unwrap();
}
