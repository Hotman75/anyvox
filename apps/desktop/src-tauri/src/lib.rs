//! Anyvox desktop shell: assembles the engine with the Windows, Gemini and
//! store adapters, exposes the engine's commands to the interface, relays
//! its events and snapshot, and owns the windows, the tray icon and the logs.
//!
//! The bridge, the commands' logic and the DTOs know no Tauri type (only
//! the `ipc` wrappers, the window, the tray and [`app`] do), so tests drive
//! them around an engine running on fakes, without any window.

pub mod app;
pub mod app_icon;
pub mod arranged;
pub mod bridge;
pub mod bubble_fit;
pub mod bubble_window;
pub mod cable_setup;
pub mod command_names;
pub mod commands;
pub mod dto;
pub mod error;
pub mod exiting;
pub mod floating;
pub mod key_check;
pub mod key_generations;
pub mod labels;
pub mod language_catalog;
pub mod logging;
pub mod main_close;
pub mod main_fit;
pub mod main_placement;
pub mod onboarding_entry;
pub mod outside_toggle;
pub mod placement;
pub mod quit;
pub mod recording;
pub mod request_order;
pub mod reveal;
pub mod screens;
pub mod settings_page;
pub mod settings_requests;
pub mod shell;
pub mod spending_cap;
pub mod spending_notice;
pub mod start_needs;
pub mod start_refusals;
pub mod startup_dialog;
pub mod subtitles_window;
pub mod text_visibility;
pub mod toggle_shortcut;
pub mod topmost;
pub mod translation_model;
pub mod tray;
pub mod tray_menu;
pub mod tray_texts;
pub mod try_voice_owner;
pub mod typed_text;
pub mod typed_window;
pub mod ui_sink;
pub mod updates;
pub mod voices;
pub mod webview_process;
pub mod webview_recovery;
pub mod window;
pub mod window_places;
pub mod wiring;

pub use app::run;
