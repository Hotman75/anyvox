//! Global translation switch shared by window, tray and shortcut.
//!
//! Every access point sends the same command
//! ([`EngineCommand::ToggleTranslation`](crate::api::command::EngineCommand::ToggleTranslation)
//! or `SetTranslationEnabled`); this switch holds the single truth inside
//! the engine and the instant it was last switched on, for the pill's timer.

use std::time::Duration;

use crate::ports::clock::Timestamp;

/// On/off state of translation, with the time it has been on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TranslationToggle {
    on_since: Option<Timestamp>,
}

impl TranslationToggle {
    /// A switch that is off.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether translation is on.
    pub fn is_on(&self) -> bool {
        self.on_since.is_some()
    }

    /// Switches to `on` at `now`; returns whether the state changed.
    pub fn set(&mut self, on: bool, now: Timestamp) -> bool {
        if on == self.is_on() {
            return false;
        }
        self.on_since = on.then_some(now);
        true
    }

    /// Flips the switch at `now`; returns the new state.
    pub fn toggle(&mut self, now: Timestamp) -> bool {
        let on = !self.is_on();
        self.set(on, now);
        on
    }

    /// Time since translation was switched on (zero when off).
    pub fn elapsed(&self, now: Timestamp) -> Duration {
        self.on_since
            .map_or(Duration::ZERO, |since| now.saturating_duration_since(since))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_and_times_the_on_period() {
        let start = Timestamp::from_origin(Duration::from_secs(5));
        let mut toggle = TranslationToggle::new();
        assert!(!toggle.is_on());
        assert!(toggle.toggle(start));
        assert!(
            !toggle.set(true, start + Duration::from_secs(1)),
            "no change"
        );
        assert_eq!(
            toggle.elapsed(start + Duration::from_secs(3)),
            Duration::from_secs(3)
        );
        assert!(!toggle.toggle(start + Duration::from_secs(4)));
        assert_eq!(
            toggle.elapsed(start + Duration::from_secs(9)),
            Duration::ZERO
        );
    }
}
