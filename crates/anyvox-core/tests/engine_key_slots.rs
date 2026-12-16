//! Free and paid keys: which slot the engine uses, how storing, deleting
//! and selecting a key move it, that the choice is saved, and that no
//! session opened with a previous key goes on.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::api_keys::ApiKeysSnapshot;
use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::reply::Reply;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::config::mode::Mode;
use anyvox_core::config::settings::Settings;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::key_vault::KeyVault;
use anyvox_core::ports::secrets::ApiKey;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::{BlockCause, SessionState};
use anyvox_testkit::fake_session::OpenBehavior;
use anyvox_testkit::memory_secrets::MemorySecretStore;
use anyvox_testkit::memory_settings::MemorySettingsStore;
use anyvox_testkit::signals;
use engine_support::{Harness, settings_with_languages};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

fn speech(seconds: f64) -> Vec<f32> {
    signals::speech_like(RATE, Duration::from_secs_f64(seconds), 5)
}

/// Engine on saved `active` slot with the given keys stored.
fn harness(active: KeySlot, free: Option<&str>, paid: Option<&str>) -> Harness {
    let saved = Settings {
        active_key: active,
        ..settings_with_languages()
    };
    let keys = MemorySecretStore::with_keys(free, paid).expect("valid keys");
    Harness::with_stores(Policy::default(), saved, keys)
}

fn store(slot: KeySlot) -> EngineCommand {
    EngineCommand::SetApiKey {
        slot,
        key: ApiKey::new(format!("{slot:?}-key")).expect("valid key"),
    }
}

/// Selects `slot` and returns the engine's answer.
fn select(h: &mut Harness, slot: KeySlot) -> Result<(), ErrorCode> {
    let (reply, answer) = Reply::channel();
    h.command(EngineCommand::SelectApiKey { slot, reply });
    answer.recv().expect("answered")
}

/// Translation on, a sentence spoken: a session is open.
fn translating(h: &mut Harness) {
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    assert_eq!(h.snapshot().outbound.state, SessionState::Streaming);
}

/// A session opened, then translation switched off: it stays warm.
fn warm(h: &mut Harness) {
    translating(h);
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_eq!(h.snapshot().outbound.state, SessionState::Warm);
}

/// Translation on, every session refused with `reason`: blocked.
fn blocked_by(h: &mut Harness, reason: CloseReason, cause: BlockCause) {
    h.service.set_open_behavior(OpenBehavior::Fail(reason));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    h.run(&signals::silence(RATE, Duration::from_millis(1_000)));
    assert_eq!(h.snapshot().outbound.state, SessionState::Blocked(cause));
    h.service.set_open_behavior(OpenBehavior::Ready);
}

fn presence_events(h: &Harness) -> usize {
    h.events
        .iter()
        .filter(|event| matches!(event, EngineEvent::ApiKeyPresenceChanged(_)))
        .count()
}

fn key_in_use_events(h: &Harness) -> usize {
    h.events
        .iter()
        .filter(|event| matches!(event, EngineEvent::KeyInUseChanged))
        .count()
}

fn errors(h: &Harness, code: ErrorCode) -> usize {
    h.events
        .iter()
        .filter(|event| matches!(event, EngineEvent::Error { code: c, .. } if *c == code))
        .count()
}

/// Stores a key in `slot` through the confirmed command; returns the answer.
fn store_confirmed(h: &mut Harness, slot: KeySlot) -> Result<(), ErrorCode> {
    let (reply, answer) = Reply::channel();
    h.command(EngineCommand::SetApiKeyConfirmed {
        slot,
        key: ApiKey::new("confirmed-key").expect("valid key"),
        reply,
    });
    answer.recv().expect("answered")
}

fn keys(h: &Harness) -> ApiKeysSnapshot {
    h.snapshot().api_keys
}

fn saved_slot(h: &Harness) -> KeySlot {
    h.settings.saved().expect("saved").active_key
}

/// Everything that says which slot is in use agrees on `slot`.
fn assert_active(h: &Harness, slot: KeySlot) {
    assert_eq!(keys(h).active, slot, "snapshot");
    assert_eq!(h.snapshot().settings.active_key, slot, "settings");
    assert_eq!(h.active_key.get(), slot, "connector's cell");
}

#[test]
fn starts_on_the_saved_slot() {
    let h = harness(KeySlot::Paid, Some("free"), Some("paid"));
    assert_active(&h, KeySlot::Paid);
    assert_eq!(
        keys(&h),
        ApiKeysSnapshot {
            free: true,
            paid: true,
            active: KeySlot::Paid
        }
    );
    assert!(h.snapshot().api_key_present);
}

#[test]
fn starts_on_the_other_slot_when_the_saved_one_is_empty() {
    let h = harness(KeySlot::Paid, Some("free"), None);
    assert_active(&h, KeySlot::Free);
    assert_eq!(saved_slot(&h), KeySlot::Free, "the fallback is saved");
    assert!(h.snapshot().api_key_present);
}

#[test]
fn starts_on_the_saved_slot_when_no_key_is_stored() {
    let h = harness(KeySlot::Paid, None, None);
    assert_active(&h, KeySlot::Paid);
    assert!(!h.snapshot().api_key_present);
}

#[test]
fn an_unreadable_saved_slot_is_not_abandoned() {
    let vault = MemorySecretStore::with_keys(Some("free"), Some("paid")).expect("valid keys");
    vault.set_slot_failure(KeySlot::Paid, Some(ErrorCode::SecretStoreUnavailable));
    let saved = Settings {
        active_key: KeySlot::Paid,
        ..settings_with_languages()
    };
    let settings = MemorySettingsStore::with(saved);
    let h = Harness::with_store_handles(Policy::default(), settings, vault);
    assert_active(&h, KeySlot::Paid);
    assert_eq!(saved_slot(&h), KeySlot::Paid, "the saved choice stays");
    assert_eq!(h.settings.saves(), 0);
    assert!(h.events.contains(&EngineEvent::Error {
        direction: None,
        code: ErrorCode::SecretStoreUnavailable,
    }));
}

#[test]
fn unreadable_settings_are_not_overwritten_by_the_fallback() {
    let saved = Settings {
        active_key: KeySlot::Free,
        ..settings_with_languages()
    };
    let settings = MemorySettingsStore::with(saved.clone());
    settings.set_failure(Some(ErrorCode::SettingsUnavailable));
    let vault = MemorySecretStore::with_keys(None, Some("paid")).expect("valid keys");
    let h = Harness::with_store_handles(Policy::default(), settings, vault);
    // The default settings name the free slot, which is empty: the paid
    // key is used, in memory only.
    assert_eq!(h.active_key.get(), KeySlot::Paid);
    assert_eq!(keys(&h).active, KeySlot::Paid);
    assert_eq!(h.snapshot().settings.active_key, KeySlot::Paid);
    assert_eq!(h.settings.saves(), 0, "nothing written");
    h.settings.set_failure(None);
    assert_eq!(h.settings.saved(), Some(saved), "the file is as it was");
}

#[test]
fn a_first_key_makes_its_slot_the_one_in_use() {
    let mut h = harness(KeySlot::Free, None, None);
    h.command(store(KeySlot::Paid));
    assert_active(&h, KeySlot::Paid);
    assert_eq!(saved_slot(&h), KeySlot::Paid);
    assert!(h.snapshot().api_key_present);
    assert!(h.events.contains(&EngineEvent::ApiKeyPresenceChanged(true)));
    assert!(
        h.events
            .contains(&EngineEvent::ApiKeysChanged(ApiKeysSnapshot {
                free: false,
                paid: true,
                active: KeySlot::Paid,
            }))
    );
}

#[test]
fn a_key_stored_in_the_other_slot_leaves_the_key_in_use() {
    let mut h = harness(KeySlot::Free, Some("free"), None);
    h.command(store(KeySlot::Paid));
    assert_active(&h, KeySlot::Free);
    assert!(keys(&h).paid);
    let stored = h.secrets.load_key(KeySlot::Paid).expect("readable");
    assert_eq!(stored.expect("stored").expose(), "Paid-key");
    assert_eq!(presence_events(&h), 0, "the key in use did not change");
}

#[test]
fn deleting_the_key_in_use_falls_back_to_the_other() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    warm(&mut h);
    let session = h.service.last().expect("opened");

    h.command(EngineCommand::ClearApiKey(KeySlot::Free));
    assert!(
        session.closed_by_client(),
        "no session goes on with a deleted key"
    );
    assert_active(&h, KeySlot::Paid);
    assert_eq!(saved_slot(&h), KeySlot::Paid);
    assert!(h.snapshot().api_key_present);
    assert!(
        !matches!(h.snapshot().outbound.state, SessionState::Blocked(_)),
        "not blocked: the other key takes over"
    );
    assert!(
        !h.events.iter().any(|event| matches!(
            event,
            EngineEvent::Error {
                code: ErrorCode::ApiKeyMissing,
                ..
            } | EngineEvent::StateChanged {
                state: SessionState::Blocked(_),
                ..
            }
        )),
        "never blocked on a missing key"
    );
    assert_eq!(presence_events(&h), 0, "a key stays in use");
    assert_eq!(key_in_use_events(&h), 1);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    assert_eq!(h.snapshot().outbound.state, SessionState::Streaming);
    assert_eq!(h.service.opened(), 2, "a new session with the other key");
}

#[test]
fn deleting_the_key_in_use_is_refused_while_translating() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    translating(&mut h);
    let session = h.service.last().expect("opened");

    h.command(EngineCommand::ClearApiKey(KeySlot::Free));
    assert_eq!(errors(&h, ErrorCode::KeySwitchBusy), 1);
    assert!(keys(&h).free, "still stored");
    assert!(h.secrets.has_key(KeySlot::Free).expect("readable"));
    assert_active(&h, KeySlot::Free);
    assert!(!session.closed_by_client());
    assert_eq!(h.snapshot().outbound.state, SessionState::Streaming);
}

#[test]
fn deleting_the_only_key_in_use_is_allowed_while_translating() {
    let mut h = harness(KeySlot::Free, Some("free"), None);
    translating(&mut h);
    h.command(EngineCommand::ClearApiKey(KeySlot::Free));
    assert_eq!(errors(&h, ErrorCode::KeySwitchBusy), 0);
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::KeyMissing)
    );
}

#[test]
fn deleting_the_key_in_use_closes_its_warm_session() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    warm(&mut h);
    let session = h.service.last().expect("opened");
    h.command(EngineCommand::ClearApiKey(KeySlot::Free));
    assert!(session.closed_by_client());
    assert_eq!(h.snapshot().outbound.state, SessionState::Off);
}

#[test]
fn deleting_the_key_in_use_keeps_a_configuration_block() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    blocked_by(
        &mut h,
        CloseReason::Configuration,
        BlockCause::Configuration,
    );
    h.command(EngineCommand::ClearApiKey(KeySlot::Free));
    assert_active(&h, KeySlot::Paid);
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::Configuration)
    );
}

#[test]
fn deleting_the_other_key_leaves_the_session_alone() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    let session = h.service.last().expect("opened");

    h.command(EngineCommand::ClearApiKey(KeySlot::Paid));
    assert!(!session.closed_by_client());
    assert_active(&h, KeySlot::Free);
    assert!(!keys(&h).paid);
    assert_eq!(h.snapshot().outbound.state, SessionState::Streaming);
}

#[test]
fn deleting_the_last_key_blocks_on_the_missing_key() {
    let mut h = harness(KeySlot::Paid, None, Some("paid"));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.command(EngineCommand::ClearApiKey(KeySlot::Paid));
    assert_active(&h, KeySlot::Paid);
    assert!(!h.snapshot().api_key_present);
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::KeyMissing)
    );
    assert!(
        h.events
            .contains(&EngineEvent::ApiKeyPresenceChanged(false))
    );
}

#[test]
fn selecting_a_slot_closes_the_warm_session_of_the_previous_key() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    warm(&mut h);
    let session = h.service.last().expect("opened");

    assert_eq!(select(&mut h, KeySlot::Paid), Ok(()));
    assert_active(&h, KeySlot::Paid);
    assert_eq!(saved_slot(&h), KeySlot::Paid, "the choice is saved");
    assert!(session.closed_by_client(), "no audio on the previous key");
    assert!(h.events.iter().any(
        |event| matches!(event, EngineEvent::ApiKeysChanged(keys) if keys.active == KeySlot::Paid)
    ));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&speech(0.5));
    assert_eq!(h.service.opened(), 2, "a new session, on the paid key");
}

#[test]
fn selecting_is_refused_while_translating() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    translating(&mut h);
    let session = h.service.last().expect("opened");
    let saves = h.settings.saves();

    assert_eq!(select(&mut h, KeySlot::Paid), Err(ErrorCode::KeySwitchBusy));
    assert_active(&h, KeySlot::Free);
    assert_eq!(h.settings.saves(), saves, "nothing saved");
    assert!(!session.closed_by_client());
    assert!(
        !h.events
            .iter()
            .any(|event| matches!(event, EngineEvent::Error { .. })),
        "the answer alone says it"
    );
}

#[test]
fn selecting_is_refused_while_trying_the_voice() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    assert_eq!(select(&mut h, KeySlot::Paid), Err(ErrorCode::KeySwitchBusy));
    assert_active(&h, KeySlot::Free);
    h.command(EngineCommand::SetMode(Mode::Call));
    assert_eq!(
        select(&mut h, KeySlot::Paid),
        Ok(()),
        "allowed once stopped"
    );
}

#[test]
fn selecting_the_slot_in_use_is_a_no_op() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    translating(&mut h);
    let session = h.service.last().expect("opened");
    assert_eq!(select(&mut h, KeySlot::Free), Ok(()));
    assert!(!session.closed_by_client());
}

#[test]
fn selecting_an_empty_slot_is_refused() {
    let mut h = harness(KeySlot::Free, Some("free"), None);
    let saves = h.settings.saves();
    assert_eq!(select(&mut h, KeySlot::Paid), Err(ErrorCode::ApiKeyMissing));
    assert_active(&h, KeySlot::Free);
    assert_eq!(h.settings.saves(), saves, "nothing saved");
}

#[test]
fn selecting_the_other_key_lifts_a_rejected_key_block() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    blocked_by(&mut h, CloseReason::KeyRejected, BlockCause::KeyRejected);

    assert_eq!(
        select(&mut h, KeySlot::Paid),
        Ok(()),
        "a block does not lock the switch"
    );
    assert_eq!(h.snapshot().outbound.state, SessionState::Dormant);
    assert_eq!(h.snapshot().outbound.last_error, None);
}

#[test]
fn selecting_the_other_key_lifts_a_block_on_the_project() {
    for (reason, cause) in [
        (
            CloseReason::VerificationRequired,
            BlockCause::VerificationRequired,
        ),
        (CloseReason::BillingStopped, BlockCause::BillingStopped),
    ] {
        let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
        blocked_by(&mut h, reason, cause);

        assert_eq!(select(&mut h, KeySlot::Paid), Ok(()), "{cause:?}");
        assert_eq!(h.snapshot().outbound.state, SessionState::Dormant);
        assert_eq!(h.snapshot().outbound.last_error, None);
    }
}

#[test]
fn selecting_the_other_key_lifts_a_quota_block() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    blocked_by(&mut h, CloseReason::Quota, BlockCause::Quota);

    assert_eq!(select(&mut h, KeySlot::Paid), Ok(()));
    assert_eq!(h.snapshot().outbound.state, SessionState::Dormant);
    assert_eq!(h.snapshot().outbound.last_error, None);
}

#[test]
fn selecting_the_other_key_keeps_a_configuration_block() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    blocked_by(
        &mut h,
        CloseReason::Configuration,
        BlockCause::Configuration,
    );

    assert_eq!(select(&mut h, KeySlot::Paid), Ok(()));
    assert_active(&h, KeySlot::Paid);
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::Configuration),
        "another key does not fix the configuration"
    );
}

#[test]
fn replacing_the_key_in_use_closes_its_warm_session() {
    let mut h = harness(KeySlot::Free, Some("free"), None);
    warm(&mut h);
    let session = h.service.last().expect("opened");
    let presence = presence_events(&h);

    h.command(store(KeySlot::Free));
    assert!(session.closed_by_client(), "no audio on the replaced key");
    assert_eq!(
        presence_events(&h),
        presence,
        "the key in use was present before and after"
    );
}

#[test]
fn replacing_the_key_in_use_tells_the_key_changed() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    h.command(store(KeySlot::Free));
    assert!(
        key_in_use_events(&h) >= 1,
        "same slot, same presence, new key"
    );
    let before = key_in_use_events(&h);
    assert_eq!(select(&mut h, KeySlot::Paid), Ok(()));
    assert_eq!(key_in_use_events(&h), before + 1);
    // A key stored in the slot not in use changes nothing in use.
    let before = key_in_use_events(&h);
    h.command(store(KeySlot::Free));
    assert_eq!(key_in_use_events(&h), before);
}

#[test]
fn replacing_the_key_in_use_is_refused_while_translating() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    translating(&mut h);
    let session = h.service.last().expect("opened");

    h.command(store(KeySlot::Free));
    assert_eq!(errors(&h, ErrorCode::KeySwitchBusy), 1, "reported");
    assert_eq!(
        store_confirmed(&mut h, KeySlot::Free),
        Err(ErrorCode::KeySwitchBusy),
        "answered"
    );
    assert_eq!(
        errors(&h, ErrorCode::KeySwitchBusy),
        1,
        "answered, not reported"
    );
    assert_eq!(
        h.secrets
            .load_key(KeySlot::Free)
            .expect("readable")
            .expect("stored")
            .expose(),
        "free",
        "the key in use is kept"
    );
    assert!(!session.closed_by_client());
    // The other slot can still be filled.
    assert_eq!(store_confirmed(&mut h, KeySlot::Paid), Ok(()));
    assert!(!session.closed_by_client());
}

#[test]
fn replacing_a_rejected_key_in_use_is_allowed_while_on() {
    let mut h = harness(KeySlot::Free, Some("free"), None);
    blocked_by(&mut h, CloseReason::KeyRejected, BlockCause::KeyRejected);
    assert_eq!(store_confirmed(&mut h, KeySlot::Free), Ok(()));
    assert!(!matches!(
        h.snapshot().outbound.state,
        SessionState::Blocked(_)
    ));
}

#[test]
fn a_kept_block_is_not_reported_again() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    blocked_by(
        &mut h,
        CloseReason::Configuration,
        BlockCause::Configuration,
    );
    let reported = errors(&h, ErrorCode::ConfigurationRejected);
    assert!(reported >= 1);
    assert_eq!(select(&mut h, KeySlot::Paid), Ok(()));
    assert_eq!(
        h.snapshot().outbound.state,
        SessionState::Blocked(BlockCause::Configuration)
    );
    assert_eq!(errors(&h, ErrorCode::ConfigurationRejected), reported);
}

#[test]
fn the_answer_waits_for_the_snapshot() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    let (reply, answer) = Reply::channel();
    h.engine.handle(EngineCommand::SelectApiKey {
        slot: KeySlot::Paid,
        reply,
    });
    assert!(answer.try_recv().is_err(), "held until published");
    h.engine.send_replies();
    assert_eq!(answer.try_recv(), Ok(Ok(())));
}

/// Blocked for a cause another key does not resolve, speech going on: the
/// key changes (selected, replaced, or the one in use deleted) and no
/// session opens past the block.
#[test]
fn a_key_change_during_speech_does_not_connect_past_a_kept_block() {
    let changes: [fn(&mut Harness); 3] = [
        |h| assert_eq!(select(h, KeySlot::Paid), Ok(())),
        |h| assert_eq!(store_confirmed(h, KeySlot::Free), Ok(())),
        |h| h.command(EngineCommand::ClearApiKey(KeySlot::Free)),
    ];
    for change in changes {
        let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
        blocked_by(
            &mut h,
            CloseReason::Configuration,
            BlockCause::Configuration,
        );
        h.run(&speech(0.3));
        let opened = h.service.opened();

        change(&mut h);
        h.run(&speech(0.2));
        assert_eq!(h.service.opened(), opened, "no connection past the block");
        assert_eq!(
            h.snapshot().outbound.state,
            SessionState::Blocked(BlockCause::Configuration)
        );
    }
}

/// Deleting the key in use while the other slot holds one: connections are
/// pointed at the other slot before the key is deleted, so one opening at
/// that moment never finds the slot in use empty.
#[test]
fn deleting_the_key_in_use_points_to_the_other_first() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    h.secrets.watch_active_at_deletes(h.active_key.clone());
    h.command(EngineCommand::ClearApiKey(KeySlot::Free));
    assert_eq!(h.secrets.active_at_deletes(), vec![KeySlot::Paid]);
    assert_active(&h, KeySlot::Paid);
}

/// The deletion fails: the key in use stays where it was, cell included.
#[test]
fn a_failed_deletion_of_the_key_in_use_changes_nothing() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    h.secrets
        .set_slot_failure(KeySlot::Free, Some(ErrorCode::SecretStoreUnavailable));
    h.command(EngineCommand::ClearApiKey(KeySlot::Free));
    assert_eq!(errors(&h, ErrorCode::SecretStoreUnavailable), 1);
    assert_active(&h, KeySlot::Free);
    assert!(keys(&h).free);
    assert_eq!(saved_slot(&h), KeySlot::Free);
}

/// The choice cannot be saved: the selection is refused with the store's
/// code and the key in use stays, so a restart does not bring another one
/// back.
#[test]
fn selecting_is_refused_when_the_choice_cannot_be_saved() {
    let mut h = harness(KeySlot::Free, Some("free"), Some("paid"));
    warm(&mut h);
    let session = h.service.last().expect("opened");
    h.settings.set_failure(Some(ErrorCode::SettingsUnavailable));

    assert_eq!(
        select(&mut h, KeySlot::Paid),
        Err(ErrorCode::SettingsUnavailable)
    );
    assert_active(&h, KeySlot::Free);
    assert_eq!(key_in_use_events(&h), 0);
    assert!(!session.closed_by_client(), "nothing changed");

    h.settings.set_failure(None);
    assert_eq!(select(&mut h, KeySlot::Paid), Ok(()));
    assert_active(&h, KeySlot::Paid);
    assert_eq!(saved_slot(&h), KeySlot::Paid);
}
