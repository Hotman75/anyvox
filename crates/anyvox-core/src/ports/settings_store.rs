//! Settings persistence port.

use crate::config::settings::Settings;
use crate::error::ErrorCode;

/// Loads and saves user settings (never the API key).
pub trait SettingsStore: Send + Sync {
    /// Reads saved settings, migrated to the current version; `None` on first run.
    fn load(&self) -> Result<Option<Settings>, ErrorCode>;

    /// Saves `settings`, replacing the previous ones.
    fn save(&self, settings: &Settings) -> Result<(), ErrorCode>;
}
