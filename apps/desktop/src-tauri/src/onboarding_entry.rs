//! How the main window enters the first-use walkthrough during this run of
//! the app. Kept here because that window is destroyed when it gives way to
//! the bubble or the tray icon. Never saved: a restart asks again. Knows no
//! Tauri type.

use std::sync::{Mutex, PoisonError};

use serde::Serialize;

/// Why the walkthrough is not finished.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OnboardingEntry {
    /// Never finished, or interrupted by the end of an earlier run.
    #[default]
    Unfinished,
    /// Put off with "Later" during this run.
    Postponed,
    /// Asked again from the settings: shown from its first screen.
    Replayed,
}

/// The entry of this run.
#[derive(Debug, Default)]
pub struct OnboardingSession(Mutex<OnboardingEntry>);

impl OnboardingSession {
    /// How to enter the walkthrough now.
    pub fn entry(&self) -> OnboardingEntry {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// "Later" was chosen.
    pub fn postpone(&self) {
        self.set(OnboardingEntry::Postponed);
    }

    /// The walkthrough is marked finished (`done`), or to be shown again.
    pub fn marked(&self, done: bool) {
        self.set(if done {
            OnboardingEntry::Unfinished
        } else {
            OnboardingEntry::Replayed
        });
    }

    fn set(&self, entry: OnboardingEntry) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = entry;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_holds_until_the_walkthrough_is_asked_again_or_finished() {
        let session = OnboardingSession::default();
        assert_eq!(session.entry(), OnboardingEntry::Unfinished);
        session.postpone();
        assert_eq!(session.entry(), OnboardingEntry::Postponed);
        assert_eq!(session.entry(), OnboardingEntry::Postponed);
        session.marked(false);
        assert_eq!(session.entry(), OnboardingEntry::Replayed);
        session.marked(true);
        assert_eq!(session.entry(), OnboardingEntry::Unfinished);
    }

    #[test]
    fn the_window_reads_it_in_camel_case() {
        let names = [
            OnboardingEntry::Unfinished,
            OnboardingEntry::Postponed,
            OnboardingEntry::Replayed,
        ]
        .map(|entry| serde_json::to_value(entry).unwrap());
        assert_eq!(names, ["unfinished", "postponed", "replayed"]);
    }
}
