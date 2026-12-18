//! Boundaries between the core and its adapters (audio, service, storage, time).
//!
//! All ports are synchronous and runtime-agnostic: calls on audio paths never
//! block, and readiness is signalled through [`notify::Notify`].

pub mod active_key;
pub mod app_audio;
pub mod app_levels;
pub mod app_volume;
pub mod calendar;
pub mod clock;
pub mod devices;
pub mod key_vault;
pub mod notify;
pub mod secrets;
pub mod separator;
pub mod settings_store;
pub mod sink;
pub mod source;
pub mod stream_health;
pub mod translation;
pub mod usage_store;
pub mod virtual_mic;
pub mod voice_catalog;
pub mod voice_preview;
pub mod voice_print;
pub mod volume_restore;
