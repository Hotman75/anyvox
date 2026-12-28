//! Application: start-up, plugins, commands, and the rule that only "Quit"
//! exits (closing the window does not, unless the user chose so: then it
//! goes through "Quit" too, see [`crate::main_close`]).

use std::sync::{Arc, Mutex, PoisonError};

use anyvox_audio_win::keep_process_responsive;
use anyvox_core::error::ErrorCode;
use anyvox_gemini::{CatalogDownload, ModelCell};
use anyvox_store::{DataDir, LanguageCatalogCache, ModelCache, former_separation};
use tauri::{AppHandle, Emitter, Manager, RunEvent};

use crate::bridge;
use crate::bridge::text_log::TextLog;
use crate::bubble_fit::BubbleLift;
use crate::bubble_window::BubblePosition;
use crate::cable_setup;
use crate::commands::{
    api_key, app_icon, cable, devices, engine, external, languages, listen, mode, onboarding,
    recording, settings, shortcut, speak, spending, text, typed_text, updates as updates_cmd,
    usage, voices, window as window_cmd,
};
use crate::dto::language_catalog::LanguageCatalogDto;
use crate::exiting::Exiting;
use crate::language_catalog::{CatalogOrigin, LANGUAGE_CATALOG_CHANNEL, LanguageCatalogService};
use crate::logging;
use crate::main_fit::MainFit;
use crate::main_placement::MainPlacement;
use crate::onboarding_entry::OnboardingSession;
use crate::settings_requests::SettingsRequests;
use crate::shell::Shell;
use crate::start_refusals::StartRefusals;
use crate::startup_dialog;
use crate::subtitles_window::{self, SubtitlesPosition};
use crate::text_visibility::TextVisibility;
use crate::toggle_shortcut::windows_keys::WindowsKeys;
use crate::toggle_shortcut::{PauseShortcut, ToggleShortcut, TypedShortcut};
use crate::translation_model::TranslationModelService;
use crate::tray;
use crate::typed_window::TypedPosition;
use crate::ui_sink::TauriSink;
use crate::updates;
use crate::voices::Voices;
use crate::webview_recovery::RecoveryAttempts;
use crate::wiring::{self, Wiring};
use crate::{floating, window, window_places};

/// Folder of the log files, under the data folder.
const LOG_FOLDER: &str = "logs";

/// The running engine, taken and stopped when the application exits.
struct EngineSlot(Mutex<Option<Wiring>>);

/// Runs the application until "Quit".
pub fn run() {
    let data_dir = DataDir::standard().ok();
    let log_dir = data_dir
        .as_ref()
        .map_or_else(logging::fallback_dir, |dir| dir.root().join(LOG_FOLDER));
    logging::init(Some(log_dir.clone()));
    // Before the windows: their own processes inherit the priority.
    keep_process_responsive();

    let built = tauri::Builder::default()
        // First: a second launch reopens this instance's window and exits
        // while the plugins load, before `setup` starts a second engine.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            floating::to_main(app);
        }))
        // Opens one constant page in the browser, from Rust only (see
        // `commands::external`): no webview is granted the plugin itself.
        .plugin(tauri_plugin_opener::init())
        // "Save as" for the "speak" recording, opened from Rust only (see
        // `commands::recording`): no webview is granted the plugin itself.
        .plugin(tauri_plugin_dialog::init())
        // Spending notifications, shown from Rust only (see
        // `spending_notice`): no webview is granted the plugin itself.
        .plugin(tauri_plugin_notification::init())
        // Shortcuts that switch and pause translation, registered from Rust
        // only (see `toggle_shortcut`): no webview is granted the plugin.
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        // Updates of the application, from Rust only (see `updates`): no
        // webview is granted the plugin itself.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(SettingsRequests::default())
        .manage(BubblePosition::default())
        .manage(BubbleLift::default())
        .manage(SubtitlesPosition::default())
        .manage(TypedPosition::default())
        .manage(MainPlacement::default())
        .manage(MainFit::default())
        .manage(StartRefusals::default())
        .manage(OnboardingSession::default())
        .manage(RecoveryAttempts::default())
        .manage(TextVisibility::default())
        .manage(Exiting::default())
        .manage(Arc::new(cable_setup::installed()))
        .invoke_handler(tauri::generate_handler![
            engine::ipc::get_snapshot,
            engine::ipc::set_translation_enabled,
            engine::ipc::toggle_translation,
            engine::ipc::set_translation_paused,
            engine::ipc::toggle_translation_paused,
            engine::ipc::take_start_refusal,
            engine::ipc::set_call_scope,
            mode::ipc::set_mode,
            mode::ipc::finish_try_voice,
            mode::ipc::leave_try_voice,
            settings::ipc::set_languages,
            voices::ipc::voice_list,
            voices::ipc::set_voice,
            voices::ipc::play_voice_preview,
            voices::ipc::stop_voice_preview,
            settings::ipc::set_monthly_cap,
            spending::ipc::set_daily_cap,
            spending::ipc::set_stop_at_cap,
            spending::ipc::set_notify_spending,
            usage::ipc::dismiss_usage_reset,
            updates_cmd::ipc::update_status,
            updates_cmd::ipc::install_update,
            updates_cmd::ipc::postpone_update,
            updates_cmd::ipc::set_check_updates,
            settings::ipc::set_start_mode,
            shortcut::ipc::set_toggle_shortcut,
            shortcut::ipc::toggle_shortcut_problem,
            shortcut::ipc::suspend_toggle_shortcut,
            shortcut::ipc::set_pause_shortcut,
            shortcut::ipc::pause_shortcut_problem,
            shortcut::ipc::set_typed_shortcut,
            shortcut::ipc::typed_shortcut_problem,
            settings::ipc::set_currency,
            settings::ipc::set_ui_language,
            settings::ipc::set_pill_visible,
            settings::ipc::set_favorite_languages,
            settings::ipc::set_favorite_voices,
            settings::ipc::set_close_action,
            settings::ipc::set_bubble_style,
            text::ipc::set_received_as,
            text::ipc::set_text_panel_open,
            text::ipc::text_lines,
            typed_text::ipc::translate_typed_text,
            typed_text::ipc::set_typed_pinned,
            typed_text::ipc::toggle_typed_window,
            typed_text::ipc::close_typed_window,
            typed_text::ipc::typed_window_open,
            text::ipc::set_subtitles_shown,
            text::ipc::set_subtitles_pinned,
            text::ipc::set_subtitles_own_words,
            settings::ipc::set_speaker_mode,
            settings::ipc::set_translation_volume,
            settings::ipc::set_hear_own_translation,
            settings::ipc::set_theme,
            settings::ipc::set_onboarding_done,
            onboarding::ipc::onboarding_entry,
            onboarding::ipc::postpone_onboarding,
            settings::ipc::set_consent_accepted,
            devices::ipc::select_microphone,
            devices::ipc::select_headphones,
            devices::ipc::select_call_app,
            listen::ipc::select_listen_app,
            listen::ipc::set_original_volume,
            speak::ipc::set_speak_output,
            speak::ipc::set_speak_playback,
            speak::ipc::set_speak_echo_guard,
            recording::ipc::save_recording,
            recording::ipc::discard_recording,
            recording::ipc::open_recording_folder,
            api_key::ipc::verify_and_store_api_key,
            api_key::ipc::clear_api_key,
            api_key::ipc::select_api_key,
            window_cmd::ipc::set_levels_subscribed,
            window_cmd::ipc::open_settings,
            window_cmd::ipc::take_settings_section,
            window_cmd::ipc::show_bubble_window,
            window_cmd::ipc::show_main_window,
            window_cmd::ipc::fit_bubble,
            window_cmd::ipc::fit_main,
            window_cmd::ipc::widen_main,
            window_cmd::ipc::bubble_room,
            external::ipc::open_api_key_page,
            external::ipc::open_cable_page,
            cable::ipc::cable_setup_status,
            cable::ipc::install_cable,
            languages::ipc::language_catalog,
            app_icon::ipc::app_icon,
        ])
        .setup(move |app| {
            log::info!("Anyvox {} starting", env!("CARGO_PKG_VERSION"));
            let data_dir = data_dir.ok_or(ErrorCode::SettingsUnavailable)?;
            former_separation::remove(&data_dir);
            start_language_catalog(app.handle(), &data_dir)?;
            let wiring::Started {
                handle,
                events,
                voices,
                typed_texts,
                mut wiring,
            } = wiring::start(&data_dir, start_translation_model(&data_dir)?)?;
            let shell = Shell::new(handle);
            // Before the bridge: the spending notification and the tray read it.
            app.manage(shell.clone());
            updates::start(app.handle(), &shell, shut_down)?;
            app.manage(voices);
            app.manage(typed_texts);
            let sink = Arc::new(TauriSink::new(app.handle().clone(), shell.levels().clone()));
            let text = Arc::new(TextLog::default());
            app.manage(text.clone());
            wiring.attach_bridge(bridge::spawn(events, sink, shell.levels().clone(), text)?);
            app.manage(EngineSlot(Mutex::new(Some(wiring))));
            tray::build(app.handle())?;
            let keys = ToggleShortcut::new(Box::new(WindowsKeys::new(app.handle().clone())));
            let pause = PauseShortcut::new(Box::new(WindowsKeys::for_pause(app.handle().clone())));
            let typed = TypedShortcut::new(Box::new(WindowsKeys::for_typed(app.handle().clone())));
            // Before the windows: the only calls from the main thread.
            keys.start(&shell);
            pause.start(&shell);
            typed.start(&shell);
            app.manage(keys);
            app.manage(pause);
            app.manage(typed);
            window_places::load(app.handle(), &data_dir);
            window::open(app.handle());
            subtitles_window::sync(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!());
    let app = match built {
        Ok(app) => app,
        Err(error) => {
            // Setup errors are codes (`ErrorCode`) or Tauri's own errors.
            log::error!("start failed: {error}");
            log::logger().flush();
            startup_dialog::show(&log_dir);
            std::process::exit(1);
        }
    };

    app.run(|app, event| match event {
        // Destroying the last window asks to exit (no code): refused, the
        // engine keeps running. Only `exit(code)` ("Quit") goes through.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        // "Quit" or a restart: the windows now close for good, and are not
        // brought back if their web view fails meanwhile.
        RunEvent::ExitRequested { code: Some(_), .. } => mark_exiting(app),
        RunEvent::Exit => {
            mark_exiting(app);
            shut_down(app);
        }
        _ => {}
    });
}

/// The application is exiting (see [`Exiting`]).
fn mark_exiting(app: &AppHandle) {
    if let Some(exiting) = app.try_state::<Exiting>() {
        exiting.mark();
    }
}

/// Serves the language catalog at once (cache or shipped file), then
/// downloads the latest published one in the background and tells the
/// windows if it is adopted.
fn start_language_catalog(app: &AppHandle, data_dir: &DataDir) -> std::io::Result<()> {
    let service = Arc::new(LanguageCatalogService::load(LanguageCatalogCache::new(
        data_dir,
    )));
    app.manage(Arc::clone(&service));
    let emitter = app.clone();
    service.spawn_refresh(
        || CatalogDownload::published().fetch(),
        move |catalog| {
            let dto = LanguageCatalogDto::new(catalog, CatalogOrigin::Download);
            if emitter.emit(LANGUAGE_CATALOG_CHANNEL, dto).is_err() {
                log::debug!("language catalog not delivered");
            }
        },
    )?;
    Ok(())
}

/// The model the sessions ask for (cache or shipped file), kept up to date
/// with the published file in the background.
fn start_translation_model(data_dir: &DataDir) -> std::io::Result<ModelCell> {
    let service = Arc::new(TranslationModelService::load(ModelCache::new(data_dir)));
    service.spawn_refresh(|| CatalogDownload::published_model().fetch())?;
    Ok(service.cell())
}

/// Saves the places of the windows, stops the preview of a voice, then the engine (sessions closed, events
/// drained), before the process ends.
fn shut_down(app: &AppHandle) {
    window_places::save(app);
    // Before the engine: the voice would go on while the engine stops.
    if let Some(voices) = app.try_state::<Voices>() {
        voices.stop_preview();
    }
    let wiring = app
        .try_state::<EngineSlot>()
        .and_then(|slot| slot.0.lock().unwrap_or_else(PoisonError::into_inner).take());
    drop(wiring);
    log::info!("Anyvox stopped");
    log::logger().flush();
}
