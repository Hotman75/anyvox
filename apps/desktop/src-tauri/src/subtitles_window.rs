//! Subtitle band: a small frameless window showing the translated text over
//! the call. It is independent of the main window and of the bubble: there
//! whenever the user asked for it and receives text (see [`wanted`]).
//!
//! Pinned, it stays above the other windows, as the bubble does. It opens
//! where the user last left it, even at the next launch (see
//! [`crate::window_places`]); at first at the bottom of the screen, in the
//! middle.

use std::sync::{Mutex, PoisonError};

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::settings::Settings;
use tauri::{
    AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

use crate::exiting::Exiting;
use crate::placement::{self, Rect};
use crate::reveal::{self, Reveal};
use crate::shell::Shell;
use crate::window::MAIN;
use crate::{screens, text_visibility, topmost, webview_process, webview_recovery, window_places};

/// Label of the subtitle window.
pub const SUBTITLES: &str = "subtitles";

/// Size, in logical pixels: the band and the margin left for its shadow.
const WIDTH: f64 = 760.0;
const HEIGHT: f64 = 112.0;

/// First gap between the band and the bottom of the work area, in logical
/// pixels.
const GAP: f64 = 24.0;

/// Where the user last left the band, in physical pixels.
#[derive(Debug, Default)]
pub struct SubtitlesPosition(Mutex<Option<PhysicalPosition<i32>>>);

impl SubtitlesPosition {
    /// The last position, if the band was ever shown.
    pub fn get(&self) -> Option<PhysicalPosition<i32>> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remembers `position`.
    pub fn set(&self, position: PhysicalPosition<i32>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(position);
    }
}

/// Whether the band shows with these settings: asked for, and with text to
/// show.
pub fn wanted(settings: &Settings) -> bool {
    settings.subtitles.shown && settings.received_as.is_written()
}

/// Opens, closes, pins or releases the band as the settings now say. From
/// any thread: done on the main one, never inside the caller.
pub fn sync(app: &AppHandle) {
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        let Some(settings) = settings(&handle) else {
            return;
        };
        if !wanted(&settings) {
            close(&handle);
        } else if let Some(window) = handle.get_webview_window(SUBTITLES) {
            topmost::set(&window, settings.subtitles.pinned);
            text_visibility::refresh(&handle, SUBTITLES);
        } else {
            open_as(&handle, Reveal::Unfocused);
        }
    });
    if posted.is_err() {
        log::debug!("subtitles not updated: the application is closing");
    }
}

/// Opens the band as `reveal` says, if it is wanted and not there yet. Its
/// text never takes the focus from a call or a game.
pub fn open_as(app: &AppHandle, reveal: Reveal) {
    let exiting = app
        .try_state::<Exiting>()
        .is_some_and(|exiting| exiting.is_marked());
    if exiting || app.get_webview_window(SUBTITLES).is_some() {
        return;
    }
    let Some(settings) = settings(app).filter(wanted) else {
        return;
    };
    let url = WebviewUrl::App("index.html?view=subtitles".into());
    let built = WebviewWindowBuilder::new(app, SUBTITLES, url)
        .title("Anyvox")
        .inner_size(WIDTH, HEIGHT)
        .decorations(false)
        .transparent(true)
        // The page draws the band's shadow, as for the bubble.
        .shadow(false)
        .always_on_top(settings.subtitles.pinned)
        .resizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        .focused(false)
        // Placed below, once built.
        .visible(false)
        .build();
    let window = match built {
        Ok(window) => window,
        Err(error) => {
            log::error!("subtitles creation failed: {error}");
            return;
        }
    };
    log::info!("subtitles opened");
    webview_process::declare_own(&window);
    webview_recovery::watch(&window);
    place(app, &window);
    let events = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(position) => {
            remember(&events, *position);
            // Minimising and restoring move it.
            text_visibility::refresh(&events, SUBTITLES);
        }
        WindowEvent::Focused(false) => window_places::save(&events),
        // Closed from the keyboard: the setting follows, then the window.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            if let Some(shell) = events.try_state::<Shell>()
                && shell.send(EngineCommand::SetSubtitlesShown(false)).is_err()
            {
                log::warn!("subtitles not turned off");
            }
        }
        WindowEvent::Destroyed => {
            text_visibility::page_lost(&events, SUBTITLES);
            log::info!("subtitles closed");
        }
        _ => {}
    });
    reveal::show(&window, reveal);
    text_visibility::page_opened(app, SUBTITLES);
}

/// Closes the band, if shown, remembering where it was.
pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SUBTITLES) {
        if let Ok(position) = window.outer_position() {
            remember(app, position);
        }
        window_places::save(app);
        let _ = window.destroy();
    }
}

fn settings(app: &AppHandle) -> Option<Settings> {
    app.try_state::<Shell>()
        .map(|shell| shell.engine().snapshot().settings.clone())
}

/// Remembers the band's place; not while minimised (Windows then puts it
/// far off the screens).
fn remember(app: &AppHandle, position: PhysicalPosition<i32>) {
    let minimised = app
        .get_webview_window(SUBTITLES)
        .is_none_or(|window| window.is_minimized().unwrap_or(true));
    if let (false, Some(memory)) = (minimised, app.try_state::<SubtitlesPosition>()) {
        memory.set(position);
    }
}

/// Puts the new, still hidden `window` where the user last left the band;
/// else (never shown, or left on a screen that is gone) at the bottom of
/// the main window's screen, in the middle.
fn place(app: &AppHandle, window: &WebviewWindow) {
    let size = window.outer_size().unwrap_or_default();
    let last = app
        .try_state::<SubtitlesPosition>()
        .and_then(|memory| memory.get());
    if let Some(position) = last {
        let monitors = app.available_monitors().unwrap_or_default();
        let screens: Vec<Rect> = monitors.iter().map(screens::bounds).collect();
        let left = Rect::new(position.x, position.y, size.width, size.height);
        if placement::touches(left, &screens) {
            screens::move_to(window, position);
            return;
        }
        log::debug!("subtitles place off screen: first place");
    }
    let monitor = app
        .get_webview_window(MAIN)
        .and_then(|main| main.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };
    let scale = monitor.scale_factor();
    let from = window.scale_factor().unwrap_or(scale);
    let size = placement::rescaled((size.width, size.height), from, scale);
    #[allow(clippy::cast_possible_truncation)]
    let gap = (GAP * scale).round() as i32;
    let first = placement::bottom_centered(size, screens::work_area(&monitor), gap);
    screens::move_to(window, PhysicalPosition::new(first.x, first.y));
}

#[cfg(test)]
mod tests {
    use anyvox_core::config::received_as::ReceivedAs;

    use super::*;

    #[test]
    fn shown_when_asked_for_and_there_is_text() {
        let mut settings = Settings::default();
        assert!(!wanted(&settings), "off at first");
        settings.subtitles.shown = true;
        assert!(!wanted(&settings), "voice only: nothing to show");
        settings.received_as = ReceivedAs::VoiceAndText;
        assert!(wanted(&settings));
        settings.received_as = ReceivedAs::Text;
        assert!(wanted(&settings));
        settings.subtitles.shown = false;
        assert!(!wanted(&settings));
    }

    #[test]
    fn the_position_is_remembered() {
        let memory = SubtitlesPosition::default();
        assert_eq!(memory.get(), None);
        memory.set(PhysicalPosition::new(-40, 300));
        assert_eq!(memory.get(), Some(PhysicalPosition::new(-40, 300)));
    }
}
