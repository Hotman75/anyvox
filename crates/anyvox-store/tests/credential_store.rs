//! The API keys in the Windows Credential Manager, on a dedicated test
//! credential (never a development or production one), cleaned up afterwards.

#[allow(dead_code)] // each test binary uses part of the helpers
mod common;

use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::ports::key_vault::KeyVault;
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

#[test]
fn the_two_slots_are_separate_credentials() {
    let cred = TestCredential::new("two-slots");
    let store = &cred.store;

    store
        .save_key(KeySlot::Paid, &ApiKey::new("test-key-paid").unwrap())
        .unwrap();
    assert!(!store.has_key(KeySlot::Free).unwrap());
    assert!(
        !store.has_api_key().unwrap(),
        "the single view is the free slot"
    );
    assert_eq!(
        store.load_key(KeySlot::Paid).unwrap().unwrap().expose(),
        "test-key-paid"
    );

    store
        .save_api_key(&ApiKey::new("test-key-free").unwrap())
        .unwrap();
    assert_eq!(
        store.load_key(KeySlot::Free).unwrap().unwrap().expose(),
        "test-key-free"
    );

    store.delete_all().unwrap();
    for slot in KeySlot::ALL {
        assert!(!store.has_key(slot).unwrap(), "{slot:?}");
    }
}
