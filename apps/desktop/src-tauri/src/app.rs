//! Application: start-up, plugins, commands, and the rule that only "Quit"
//! exits (closing the window does not).

use std::sync::{Arc, Mutex, PoisonError};

use anyvox_core::error::ErrorCode;
use anyvox_store::DataDir;
use tauri::{AppHandle, Manager, RunEvent};

use crate::bridge;
use crate::commands::{api_key, devices, engine, mode, settings, window as window_cmd};
use crate::labels;
use crate::logging;
use crate::settings_window::SettingsRequests;
use crate::shell::Shell;
use crate::startup_dialog;
use crate::tray;
use crate::ui_sink::TauriSink;
use crate::window;
use crate::wiring::{self, Wiring};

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

    let built = tauri::Builder::default()
        // First: a second launch reopens this instance's window and exits
        // while the plugins load, before `setup` starts a second engine.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::open(app);
        }))
        .manage(SettingsRequests::default())
        .invoke_handler(tauri::generate_handler![
            engine::ipc::get_snapshot,
            engine::ipc::set_translation_enabled,
            engine::ipc::toggle_translation,
            engine::ipc::set_direction_enabled,
            mode::ipc::set_mode,
            settings::ipc::set_languages,
            settings::ipc::set_voice,
            settings::ipc::set_monthly_cap,
            settings::ipc::set_currency,
            settings::ipc::set_ui_language,
            settings::ipc::set_pill_visible,
            settings::ipc::set_speaker_mode,
            settings::ipc::set_translation_volume,
            settings::ipc::set_hear_own_translation,
            settings::ipc::set_theme,
            devices::ipc::select_microphone,
            devices::ipc::select_headphones,
            devices::ipc::select_call_app,
            api_key::ipc::set_api_key,
            api_key::ipc::verify_and_store_api_key,
            api_key::ipc::clear_api_key,
            api_key::ipc::has_api_key,
            window_cmd::ipc::set_levels_subscribed,
            window_cmd::ipc::open_settings_window,
            window_cmd::ipc::settings_section,
        ])
        .setup(move |app| {
            log::info!("Anyvox {} starting", env!("CARGO_PKG_VERSION"));
            let data_dir = data_dir.ok_or(ErrorCode::SettingsUnavailable)?;
            let wiring::Started {
                handle,
                events,
                mut wiring,
            } = wiring::start(&data_dir)?;
            let shell = Shell::new(handle);
            let ui_language = shell.engine().snapshot().settings.ui_language;
            let sink = Arc::new(TauriSink::new(app.handle().clone()));
            wiring.attach_bridge(bridge::spawn(events, sink, shell.levels().clone())?);
            app.manage(shell);
            app.manage(EngineSlot(Mutex::new(Some(wiring))));
            let labels = labels::tray_labels(ui_language.as_ref().map(|l| l.as_str()));
            tray::build(app.handle(), &labels)?;
            window::open(app.handle());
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
        RunEvent::Exit => shut_down(app),
        _ => {}
    });
}

/// Stops the engine (sessions closed, events drained) before the process ends.
fn shut_down(app: &AppHandle) {
    let wiring = app
        .try_state::<EngineSlot>()
        .and_then(|slot| slot.0.lock().unwrap_or_else(PoisonError::into_inner).take());
    drop(wiring);
    log::info!("Anyvox stopped");
    log::logger().flush();
}
