//! Voice list: pagination, key errors, service errors.

mod common;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_fake_gemini::{FakeConfig, Scenario, TimeScale};
use anyvox_gemini::GeminiVoiceCatalog;
use common::*;

fn catalog(harness: &Harness, secrets: std::sync::Arc<MemorySecrets>) -> GeminiVoiceCatalog {
    GeminiVoiceCatalog::with_settings(secrets, harness.endpoint(), &fast_config())
}

#[test]
fn lists_every_page_of_prebuilt_voices() {
    let mut config = FakeConfig::new(KEY);
    config.voices = (0..2_500).map(|i| format!("Voice{i}")).collect();
    let harness = Harness::with_config(config);
    let voices = catalog(&harness, MemorySecrets::with_key(KEY))
        .list_prebuilt()
        .unwrap();
    assert_eq!(voices.len(), 2_500);
    assert_eq!(voices[2_499].as_str(), "Voice2499");
    let requests = harness.fake.recorder().voice_requests();
    assert_eq!(requests.len(), 3);
    assert!(requests.iter().all(|r| r.key_accepted));
    assert!(requests[0].target.contains("type=prebuilt"));
    assert!(requests.iter().all(|r| !r.target.contains("<key>")));
}

#[test]
fn describes_each_voice() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let voices = catalog(&harness, MemorySecrets::with_key(KEY))
        .list_voices()
        .unwrap();
    assert_eq!(voices.len(), 3);
    let second = &voices[1];
    assert_eq!(second.name.as_str(), "FakeVoiceB");
    assert_eq!(second.display_name.as_deref(), Some("FakeVoiceB (fake)"));
    assert_eq!(second.language_code.as_deref(), Some("fr-FR"));
    assert_eq!(second.gender.as_deref(), Some("male"));
    assert!(second.description.is_some());
}

#[test]
fn the_key_check_reads_one_page_only() {
    let mut config = FakeConfig::new(KEY);
    config.voices = (0..2_500).map(|i| format!("Voice{i}")).collect();
    let harness = Harness::with_config(config);
    assert_eq!(
        catalog(&harness, MemorySecrets::with_key(KEY)).check_key(),
        Ok(())
    );
    assert_eq!(harness.fake.recorder().voice_requests().len(), 1);
    assert_eq!(
        catalog(&harness, MemorySecrets::with_key("wrong")).check_key(),
        Err(ErrorCode::ApiKeyRejected)
    );
}

#[test]
fn key_errors() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    assert_eq!(
        catalog(&harness, MemorySecrets::with_key("wrong")).list_prebuilt(),
        Err(ErrorCode::ApiKeyRejected)
    );
    assert_eq!(
        catalog(&harness, MemorySecrets::empty()).list_prebuilt(),
        Err(ErrorCode::ApiKeyMissing)
    );
    assert_eq!(
        catalog(&harness, MemorySecrets::broken()).list_prebuilt(),
        Err(ErrorCode::SecretStoreUnavailable)
    );
}

#[test]
fn redirections_are_not_followed() {
    let mut config = FakeConfig::new(KEY);
    config.voices_status = Some(302);
    let harness = Harness::with_config(config);
    assert_eq!(
        catalog(&harness, MemorySecrets::with_key(KEY)).list_prebuilt(),
        Err(ErrorCode::Protocol)
    );
    assert_eq!(harness.fake.recorder().voice_requests().len(), 1);
}

#[test]
fn service_errors() {
    for (status, code) in [
        (429, ErrorCode::QuotaExceeded),
        (503, ErrorCode::Network),
        (402, ErrorCode::BillingStopped),
        (403, ErrorCode::ApiKeyRejected),
    ] {
        let mut config = FakeConfig::new(KEY);
        config.voices_status = Some(status);
        let harness = Harness::with_config(config);
        assert_eq!(
            catalog(&harness, MemorySecrets::with_key(KEY)).list_prebuilt(),
            Err(code),
            "status {status}"
        );
    }
}

#[test]
fn unreachable_service_is_network() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let endpoint = harness.endpoint();
    drop(harness.fake);
    let catalog =
        GeminiVoiceCatalog::with_settings(MemorySecrets::with_key(KEY), endpoint, &fast_config());
    assert_eq!(catalog.list_prebuilt(), Err(ErrorCode::Network));
}
