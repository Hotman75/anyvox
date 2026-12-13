//! Settings, API key in the system credential store, and usage totals.
//!
//! - [`secrets::CredentialSecretStore`]: the free and paid API keys, in the
//!   Windows Credential Manager only, never in a file.
//! - [`settings_file::JsonSettingsStore`]: versioned user settings.
//! - [`usage_file::JsonUsageStore`]: daily and monthly usage totals.
//! - [`language_catalog_cache::LanguageCatalogCache`]: last language
//!   catalog downloaded, read through [`language_catalog_file::parse`].
//! - [`paths::DataDir`]: where the files live (standard Windows location).

mod credential_manager;
mod json_file;
pub mod language_catalog_cache;
pub mod language_catalog_file;
pub mod paths;
pub mod secrets;
pub mod settings_file;
mod settings_schema;
pub mod usage_file;
mod wipe;

pub use language_catalog_cache::LanguageCatalogCache;
pub use paths::DataDir;
pub use secrets::CredentialSecretStore;
pub use settings_file::JsonSettingsStore;
pub use usage_file::JsonUsageStore;
