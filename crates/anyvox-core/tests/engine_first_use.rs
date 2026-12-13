//! J1-22: the first-use walkthrough and the consent notice are remembered
//! through the settings, and the walkthrough can be shown again.

mod engine_support;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use engine_support::Harness;

#[test]
fn first_use_starts_not_done_and_without_consent() {
    let h = Harness::new();
    assert!(!h.snapshot().settings.onboarding_done);
    assert!(!h.snapshot().settings.consent_accepted);
}

#[test]
fn finishing_saves_both_flags_and_tells_the_windows() {
    let mut h = Harness::new();
    let saves = h.settings.saves();

    h.command(EngineCommand::SetConsentAccepted(true));
    h.command(EngineCommand::SetOnboardingDone(true));

    let saved = h.settings.saved().expect("saved");
    assert!(saved.consent_accepted);
    assert!(saved.onboarding_done);
    assert_eq!(h.settings.saves(), saves + 2);
    assert!(h.snapshot().settings.onboarding_done);
    assert!(
        h.events
            .iter()
            .any(|e| matches!(e, EngineEvent::SettingsChanged(s) if s.onboarding_done))
    );
}

#[test]
fn showing_it_again_keeps_the_consent() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetConsentAccepted(true));
    h.command(EngineCommand::SetOnboardingDone(true));

    h.command(EngineCommand::SetOnboardingDone(false));

    let saved = h.settings.saved().expect("saved");
    assert!(!saved.onboarding_done);
    assert!(saved.consent_accepted, "accepted once, remembered");
}

#[test]
fn the_same_value_again_writes_nothing() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetOnboardingDone(true));
    let saves = h.settings.saves();
    h.command(EngineCommand::SetOnboardingDone(true));
    assert_eq!(h.settings.saves(), saves);
}
