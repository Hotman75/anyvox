//! J1-18: the key assistant's command checks a key with the service before
//! storing it. A refused key is never stored; neither ever comes back.

mod support;

use std::sync::Arc;
use std::time::Duration;

use anyvox_core::config::voices::VoiceName;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_desktop::commands::{api_key, engine};
use anyvox_desktop::dto::event::EventDto;
use anyvox_desktop::error::ShellError;
use support::{KEY, Key, Rig, wait_for};

const WAIT: Duration = Duration::from_secs(5);

/// Stands for the service: accepts [`KEY`] only.
struct FakeCatalog(Arc<dyn SecretStore>);

impl VoiceCatalog for FakeCatalog {
    fn list_prebuilt(&self) -> Result<Vec<VoiceName>, ErrorCode> {
        match self.0.load_api_key()? {
            Some(key) if key.expose() == KEY => Ok(Vec::new()),
            Some(_) => Err(ErrorCode::ApiKeyRejected),
            None => Err(ErrorCode::ApiKeyMissing),
        }
    }
}

#[test]
fn a_refused_key_is_not_stored() {
    let rig = Rig::start(Key::Missing);
    let refused =
        api_key::verify_and_store_api_key(&rig.shell, "wrong-key".to_owned(), FakeCatalog);
    assert_eq!(refused, Err(ShellError::Engine(ErrorCode::ApiKeyRejected)));
    let blank = api_key::verify_and_store_api_key(&rig.shell, "  ".to_owned(), FakeCatalog);
    assert_eq!(blank, Err(ShellError::Engine(ErrorCode::ApiKeyMissing)));
    std::thread::sleep(Duration::from_millis(200));
    assert!(!api_key::has_api_key(&rig.shell));
}

#[test]
fn an_accepted_key_is_stored_and_never_echoed() {
    let rig = Rig::start(Key::Missing);
    api_key::verify_and_store_api_key(&rig.shell, format!(" {KEY} "), FakeCatalog)
        .expect("accepted");
    assert!(wait_for(WAIT, || api_key::has_api_key(&rig.shell)));
    assert!(wait_for(WAIT, || rig
        .sink
        .events()
        .contains(&EventDto::ApiKeyPresenceChanged(true))));
    let snapshot = serde_json::to_string(&engine::get_snapshot(&rig.shell)).unwrap();
    let events = serde_json::to_string(&rig.sink.events()).unwrap();
    assert!(!snapshot.contains(KEY) && !events.contains(KEY));
}

#[test]
fn a_key_the_credential_store_refuses_is_not_confirmed() {
    let rig = Rig::start(Key::Missing);
    rig.secrets
        .set_failure(Some(ErrorCode::SecretStoreUnavailable));
    let refused = api_key::verify_and_store_api_key(&rig.shell, KEY.to_owned(), FakeCatalog);
    assert_eq!(
        refused,
        Err(ShellError::Engine(ErrorCode::SecretStoreUnavailable))
    );
    assert!(!api_key::has_api_key(&rig.shell));
}

#[test]
fn a_confirmed_key_is_stored_when_the_command_returns() {
    let rig = Rig::start(Key::Missing);
    api_key::verify_and_store_api_key(&rig.shell, KEY.to_owned(), FakeCatalog).expect("stored");
    let stored = rig
        .secrets
        .load_api_key()
        .expect("readable")
        .expect("stored");
    assert_eq!(stored.expose(), KEY);
}
