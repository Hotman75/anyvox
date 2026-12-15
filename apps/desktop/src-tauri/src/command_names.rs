// Included by `build.rs` too (`include!`): items only, no inner attribute.

/// Every command of `app.rs`'s `generate_handler!`, declared to Tauri by
/// `build.rs` so each window is granted only those it needs (see
/// `capabilities/`). A command missing here cannot be called from any
/// window.
///
/// Some are granted to no window yet and wait for milestones 2 and 3:
/// `toggle_translation`, `set_voice`, `set_monthly_cap`, `set_currency`,
/// `set_pill_visible`, `set_hear_own_translation`.
pub const COMMANDS: &[&str] = &[
    "get_snapshot",
    "set_translation_enabled",
    "toggle_translation",
    "set_call_scope",
    "set_mode",
    "leave_try_voice",
    "set_languages",
    "set_voice",
    "set_monthly_cap",
    "set_currency",
    "set_ui_language",
    "set_pill_visible",
    "set_favorite_languages",
    "set_close_action",
    "set_speaker_mode",
    "set_translation_volume",
    "set_hear_own_translation",
    "set_theme",
    "set_onboarding_done",
    "set_consent_accepted",
    "select_microphone",
    "select_headphones",
    "select_call_app",
    "select_listen_app",
    "set_original_volume",
    "set_speak_output",
    "set_speak_playback",
    "set_speak_echo_guard",
    "save_recording",
    "discard_recording",
    "open_recording_folder",
    "verify_and_store_api_key",
    "clear_api_key",
    "select_api_key",
    "set_levels_subscribed",
    "open_settings_window",
    "settings_section",
    "show_bubble_window",
    "show_main_window",
    "fit_bubble",
    "bubble_room",
    "open_api_key_page",
    "language_catalog",
    "app_icon",
];
