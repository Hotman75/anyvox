//! In-memory settings store, for tests and local fakes.

use anyvox_core::config::settings::Settings;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::settings_store::SettingsStore;

use crate::shared::Shared;

#[derive(Debug, Default)]
struct State {
    settings: Option<Settings>,
    saves: usize,
    failure: Option<ErrorCode>,
}

/// [`SettingsStore`] keeping the settings in memory. Clones share the store.
#[derive(Clone, Debug, Default)]
pub struct MemorySettingsStore {
    shared: Shared<State>,
}

impl MemorySettingsStore {
    /// A store with nothing saved yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A store holding `settings`.
    pub fn with(settings: Settings) -> Self {
        let store = Self::new();
        store.shared.lock().settings = Some(settings);
        store
    }

    /// Settings saved last, if any.
    pub fn saved(&self) -> Option<Settings> {
        self.shared.lock().settings.clone()
    }

    /// Number of successful saves.
    pub fn saves(&self) -> usize {
        self.shared.lock().saves
    }

    /// Makes every call fail with `code` (or work again with `None`).
    pub fn set_failure(&self, code: Option<ErrorCode>) {
        self.shared.lock().failure = code;
    }
}

impl SettingsStore for MemorySettingsStore {
    fn load(&self) -> Result<Option<Settings>, ErrorCode> {
        let state = self.shared.lock();
        state.failure.map_or(Ok(()), Err)?;
        Ok(state.settings.clone())
    }

    fn save(&self, settings: &Settings) -> Result<(), ErrorCode> {
        let mut state = self.shared.lock();
        state.failure.map_or(Ok(()), Err)?;
        state.settings = Some(settings.clone());
        state.saves += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_failure() {
        let store = MemorySettingsStore::new();
        assert_eq!(store.load(), Ok(None));
        let settings = Settings {
            pill_visible: false,
            ..Settings::default()
        };
        store.save(&settings).unwrap();
        assert_eq!(store.load(), Ok(Some(settings.clone())));
        assert_eq!(store.saves(), 1);
        store.set_failure(Some(ErrorCode::SettingsUnavailable));
        assert_eq!(store.save(&settings), Err(ErrorCode::SettingsUnavailable));
        assert_eq!(store.saves(), 1);
    }
}
