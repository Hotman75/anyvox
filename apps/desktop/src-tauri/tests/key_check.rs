//! J1-18: the key assistant's command checks a key with the service before
//! storing it. A refused key is never stored; neither ever comes back.

mod support;

use std::sync::Arc;
use std::time::Duration;

use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::config::voices::VoiceName;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::key_vault::KeyVault;
use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_desktop::commands::{api_key, engine};
use anyvox_desktop::dto::api_keys::KeySlotDto;
use anyvox_desktop::dto::event::EventDto;
use anyvox_desktop::error::ShellError;
use anyvox_desktop::key_generations::KeyGenerations;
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
    let refused = api_key::verify_and_store_api_key(
        &rig.shell,
        KeySlotDto::Free,
        "wrong-key".to_owned(),
        FakeCatalog,
    );
    assert_eq!(refused, Err(ShellError::Engine(ErrorCode::ApiKeyRejected)));
    let blank = api_key::verify_and_store_api_key(
        &rig.shell,
        KeySlotDto::Free,
        "  ".to_owned(),
        FakeCatalog,
    );
    assert_eq!(blank, Err(ShellError::Engine(ErrorCode::ApiKeyMissing)));
    std::thread::sleep(Duration::from_millis(200));
    assert!(!api_key::has_api_key(&rig.shell));
}

#[test]
fn an_accepted_key_is_stored_and_never_echoed() {
    let rig = Rig::start(Key::Missing);
    api_key::verify_and_store_api_key(
        &rig.shell,
        KeySlotDto::Free,
        format!(" {KEY} "),
        FakeCatalog,
    )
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
    let refused = api_key::verify_and_store_api_key(
        &rig.shell,
        KeySlotDto::Free,
        KEY.to_owned(),
        FakeCatalog,
    );
    assert_eq!(
        refused,
        Err(ShellError::Engine(ErrorCode::SecretStoreUnavailable))
    );
    assert!(!api_key::has_api_key(&rig.shell));
}

#[test]
fn a_confirmed_key_is_stored_when_the_command_returns() {
    let rig = Rig::start(Key::Missing);
    api_key::verify_and_store_api_key(&rig.shell, KeySlotDto::Free, KEY.to_owned(), FakeCatalog)
        .expect("stored");
    let stored = rig
        .secrets
        .load_api_key()
        .expect("readable")
        .expect("stored");
    assert_eq!(stored.expose(), KEY);
}

#[test]
fn a_stored_key_is_counted_when_sent_then_when_written() {
    let rig = Rig::start(Key::Missing);
    api_key::verify_and_store_api_key(&rig.shell, KeySlotDto::Free, KEY.to_owned(), FakeCatalog)
        .expect("stored");
    let expected = KeyGenerations::default();
    expected.change(KeySlot::Free, || ());
    expected.confirm(KeySlot::Free);
    let content = rig.shell.key_generations().content(KeySlot::Free);
    assert_eq!(content, expected.content(KeySlot::Free));
}

#[test]
fn a_paid_key_is_stored_apart_and_selected_on_demand() {
    let rig = Rig::start(Key::Stored);
    let keys = || rig.shell.engine().snapshot().api_keys;
    api_key::verify_and_store_api_key(&rig.shell, KeySlotDto::Paid, KEY.to_owned(), FakeCatalog)
        .expect("stored");
    assert!(wait_for(WAIT, || keys().paid));
    assert_eq!(keys().active, KeySlot::Free, "the key in use stays");
    let paid = rig.secrets.load_key(KeySlot::Paid).expect("readable");
    assert_eq!(paid.expect("stored").expose(), KEY);

    api_key::select_api_key(&rig.shell, KeySlotDto::Paid).expect("selected");
    assert!(wait_for(WAIT, || keys().active == KeySlot::Paid));
    assert!(wait_for(WAIT, || rig.sink.events().iter().any(
        |event| matches!(event, EventDto::ApiKeysChanged(keys) if keys.active == KeySlotDto::Paid)
    )));

    api_key::clear_api_key(&rig.shell, KeySlotDto::Free).expect("sent");
    assert!(wait_for(WAIT, || !keys().free));
    assert_eq!(
        api_key::select_api_key(&rig.shell, KeySlotDto::Free),
        Err(ShellError::Engine(ErrorCode::ApiKeyMissing))
    );
    assert_eq!(keys().active, KeySlot::Paid);
}

/// Accepts any key, after running `during` as if the user acted while the
/// service was being asked.
struct CheckingWhile {
    during: Box<dyn Fn() + Send + Sync>,
}

impl VoiceCatalog for CheckingWhile {
    fn list_prebuilt(&self) -> Result<Vec<VoiceName>, ErrorCode> {
        (self.during)();
        Ok(Vec::new())
    }
}

/// The slot is emptied while its new key is checked: the checked key does
/// not bring it back.
#[test]
fn a_key_deleted_during_its_check_is_not_stored() {
    let rig = Rig::start(Key::Stored);
    let shell = rig.shell.clone();
    let checked = api_key::verify_and_store_api_key(
        &rig.shell,
        KeySlotDto::Free,
        "late-key".to_owned(),
        move |_| CheckingWhile {
            during: Box::new(move || {
                api_key::clear_api_key(&shell, KeySlotDto::Free).expect("sent");
            }),
        },
    );
    assert_eq!(checked, Err(ShellError::KeyChanged));
    assert!(wait_for(WAIT, || !rig
        .shell
        .engine()
        .snapshot()
        .api_keys
        .free));
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        rig.secrets
            .load_key(KeySlot::Free)
            .expect("readable")
            .is_none()
    );
}

/// Another key is stored in the slot while a first one is checked: the
/// first does not overwrite it.
#[test]
fn a_key_replaced_during_its_check_is_not_stored() {
    let rig = Rig::start(Key::Missing);
    let shell = rig.shell.clone();
    let checked = api_key::verify_and_store_api_key(
        &rig.shell,
        KeySlotDto::Paid,
        "older-key".to_owned(),
        move |_| CheckingWhile {
            during: Box::new(move || {
                api_key::verify_and_store_api_key(
                    &shell,
                    KeySlotDto::Paid,
                    KEY.to_owned(),
                    FakeCatalog,
                )
                .expect("newer key stored");
            }),
        },
    );
    assert_eq!(checked, Err(ShellError::KeyChanged));
    let stored = rig.secrets.load_key(KeySlot::Paid).expect("readable");
    assert_eq!(stored.expect("stored").expose(), KEY);
}
