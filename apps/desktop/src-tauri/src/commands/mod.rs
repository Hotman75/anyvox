//! Commands the interface calls. They mirror the core's
//! [`EngineCommand`](anyvox_core::api::command::EngineCommand)s.
//!
//! Each family has plain functions over a [`Shell`](crate::shell::Shell),
//! which tests call without any window, and an `ipc` submodule with the thin
//! Tauri wrappers registered in the app. Failures are codes
//! ([`ShellError`](crate::error::ShellError)), never text.

pub mod api_key;
pub mod app_icon;
pub mod cable;
pub mod devices;
pub mod engine;
pub mod external;
pub mod languages;
pub mod listen;
pub mod mode;
pub mod onboarding;
pub mod recording;
pub mod settings;
pub mod shortcut;
pub mod speak;
pub mod spending;
pub mod text;
pub mod typed_text;
pub mod updates;
pub mod usage;
pub mod voices;
pub mod window;
