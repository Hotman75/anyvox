//! Declares the application's own commands, so each window is granted only
//! those it needs (see `capabilities/`).

/// Every command of `app.rs`'s `generate_handler!`. A command missing here
/// cannot be called from any window.
const COMMANDS: &[&str] = &[
    "get_snapshot",
    "set_translation_enabled",
    "toggle_translation",
    "set_direction_enabled",
    "set_mode",
    "set_languages",
    "set_voice",
    "set_monthly_cap",
    "set_currency",
    "set_ui_language",
    "set_pill_visible",
    "set_speaker_mode",
    "set_translation_volume",
    "set_hear_own_translation",
    "set_theme",
    "set_onboarding_done",
    "set_consent_accepted",
    "select_microphone",
    "select_headphones",
    "select_call_app",
    "set_api_key",
    "verify_and_store_api_key",
    "clear_api_key",
    "has_api_key",
    "select_api_key",
    "set_levels_subscribed",
    "open_settings_window",
    "settings_section",
    "show_bubble_window",
    "show_main_window",
    "open_api_key_page",
    "language_catalog",
];

fn main() {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to run the Tauri build script");
}
