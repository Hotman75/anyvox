//! Switches translation from outside the windows: global shortcuts and tray
//! icon. Goes straight to the engine, with the same switch as the window's
//! own button, and shows the main window when the start needs it or is
//! refused. Pauses and resumes it the same way.

use std::time::Instant;

use anyvox_core::error::ErrorCode;
use tauri::{AppHandle, Manager};

use crate::bubble_window::BUBBLE;
use crate::commands::engine;
use crate::dto::event::EventDto;
use crate::shell::Shell;
use crate::start_refusals::{Refusal, StartRefusals};
use crate::window::MAIN;
use crate::{floating, start_needs};

/// Starts or stops translation. Never waits: called from a window procedure.
pub fn toggle(app: &AppHandle) {
    let (Some(shell), Some(refusals)) =
        (app.try_state::<Shell>(), app.try_state::<StartRefusals>())
    else {
        return;
    };
    let snapshot = shell.engine().snapshot();
    if !snapshot.translation_enabled {
        if start_needs::main_window(&snapshot) {
            log::info!("start asked from outside: the main window is needed");
            show_main(app, None);
            return;
        }
        refusals.expect_answer(Instant::now());
    }
    if engine::toggle_translation(&shell).is_err() {
        log::warn!("translation not switched: the engine has stopped");
    }
}

/// Pauses translation, or resumes it. Does nothing while translation is off:
/// there is nothing to pause. Never waits: called from a window procedure.
pub fn toggle_pause(app: &AppHandle) {
    let Some(shell) = app.try_state::<Shell>() else {
        return;
    };
    if !shell.engine().snapshot().translation_enabled {
        log::debug!("pause asked while translation is off: ignored");
        return;
    }
    if engine::toggle_translation_paused(&shell).is_err() {
        log::warn!("translation not paused: the engine has stopped");
    }
}

/// Shows the main window when `event` refuses the start asked by [`toggle`].
pub fn observe(app: &AppHandle, event: &EventDto) {
    let Some(refusals) = app.try_state::<StartRefusals>() else {
        return;
    };
    match refusals.observe(event, Instant::now()) {
        // The bubble opens the main window for a recording by itself, but
        // has no room to tell that the cap is spent.
        Some(Refusal::Code(code))
            if code == ErrorCode::BudgetReached.as_str() || !bubble_shown(app) =>
        {
            show_main(app, Some(code));
        }
        // The bubble shows why translation is blocked.
        Some(Refusal::Blocked) if !bubble_shown(app) => show_main(app, None),
        _ => {}
    }
}

fn bubble_shown(app: &AppHandle) -> bool {
    app.get_webview_window(BUBBLE).is_some()
}

/// Shows the main window, which reads `code` if it has to be created. From
/// another thread: creating a window inside a window procedure deadlocks.
fn show_main(app: &AppHandle, code: Option<&'static str>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(code) = code
            && app.get_webview_window(MAIN).is_none()
            && let Some(refusals) = app.try_state::<StartRefusals>()
        {
            refusals.keep(code);
        }
        floating::to_main(&app);
    });
}
