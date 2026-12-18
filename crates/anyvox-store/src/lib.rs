//! Settings, API key in the system credential store, and usage totals.
//!
//! - [`secrets::CredentialSecretStore`]: the free and paid API keys, in the
//!   Windows Credential Manager only, never in a file.
//! - [`settings_file::JsonSettingsStore`]: versioned user settings.
//! - [`usage_file::JsonUsageStore`]: daily and monthly usage totals;
//!   [`deferred_usage::DeferredUsageStore`] writes them off the engine's
//!   thread, [`local_calendar::LocalCalendar`] tells when a new day starts.
//! - [`pricing_file`]: prices and free tier of the service, shipped with
//!   the program.
//! - [`language_catalog_cache::LanguageCatalogCache`]: last language
//!   catalog downloaded, read through [`language_catalog_file::parse`].
//! - [`model_cache::ModelCache`]: last model file downloaded, read through
//!   [`model_file::parse`].
//! - [`volume_restore_file::JsonVolumeRestore`]: own volume of the
//!   application lowered by the "listen" mode, set back after a crash.
//! - [`window_places_file::JsonWindowPlaces`]: where the user left the
//!   windows.
//! - [`people_voices_file`]: voice suggested for each person heard, shipped
//!   with the program.
//! - [`voice_sentences_file`]: sentence a voice says when the user listens
//!   to it before choosing, shipped with the program.
//! - [`paths::DataDir`]: where the files live (standard Windows location).

mod credential_manager;
pub mod deferred_usage;
mod json_file;
pub mod language_catalog_cache;
pub mod language_catalog_file;
pub mod local_calendar;
pub mod model_cache;
pub mod model_file;
pub mod paths;
pub mod people_voices_file;
pub mod pricing_file;
pub mod secrets;
mod set_aside;
pub mod settings_file;
mod settings_migration;
mod settings_schema;
mod settings_speak;
mod settings_voice;
pub mod usage_file;
mod usage_schema;
pub mod voice_sentences_file;
pub mod volume_restore_file;
pub mod window_places_file;
mod wipe;

pub use deferred_usage::DeferredUsageStore;
pub use language_catalog_cache::LanguageCatalogCache;
pub use local_calendar::LocalCalendar;
pub use model_cache::ModelCache;
pub use paths::DataDir;
pub use secrets::CredentialSecretStore;
pub use settings_file::JsonSettingsStore;
pub use usage_file::JsonUsageStore;
pub use volume_restore_file::JsonVolumeRestore;
pub use window_places_file::JsonWindowPlaces;
