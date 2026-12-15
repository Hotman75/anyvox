//! How the main window enters the first-use walkthrough.

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::onboarding_entry::{OnboardingEntry, OnboardingSession};

    /// How to enter the walkthrough while it is not finished.
    #[tauri::command]
    pub fn onboarding_entry(session: State<'_, OnboardingSession>) -> OnboardingEntry {
        session.entry()
    }

    /// Puts the walkthrough off until the app stops.
    #[tauri::command]
    pub fn postpone_onboarding(session: State<'_, OnboardingSession>) {
        session.postpone();
    }
}
