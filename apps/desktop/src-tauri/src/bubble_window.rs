//! Floating bubble: a small frameless window kept above the others, that
//! replaces the main window while the engine goes on. The page sizes the
//! window to the bubble; it is moved by dragging it.
//!
//! It opens where the user last left it, even at the next launch (see
//! [`crate::window_places`]). The place kept is the bubble's own, even while
//! the window is raised to show the language panel above it (see
//! [`crate::bubble_fit`]).

use std::sync::{Mutex, PoisonError};

use tauri::{
    AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

use crate::placement::{self, Rect};
use crate::reveal::{self, Reveal};
use crate::shell::Shell;
use crate::window::MAIN;
use crate::{bubble_fit, screens, webview_process, webview_recovery, window_places};

/// Label of the bubble window.
pub const BUBBLE: &str = "bubble";

/// First size, in logical pixels, before the page fits the window to the
/// bubble (bubble plus the margin left for its shadow).
const WIDTH: f64 = 420.0;
const HEIGHT: f64 = 64.0;

/// Where the user last left the bubble, in physical pixels.
#[derive(Debug, Default)]
pub struct BubblePosition(Mutex<Option<PhysicalPosition<i32>>>);

impl BubblePosition {
    /// The last position, if the user ever moved the bubble.
    pub fn get(&self) -> Option<PhysicalPosition<i32>> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remembers `position`.
    pub fn set(&self, position: PhysicalPosition<i32>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(position);
    }
}

/// Shows the bubble, creating it if needed. Returns whether it is there.
pub fn open(app: &AppHandle) -> bool {
    open_as(app, Reveal::Shown)
}

/// Shows the bubble, creating it if needed, as `reveal` says. Only
/// [`Reveal::Shown`] and [`Reveal::Focused`] bring an existing one forward.
/// Returns whether it is there.
pub fn open_as(app: &AppHandle, reveal: Reveal) -> bool {
    if let Some(window) = app.get_webview_window(BUBBLE) {
        if !matches!(reveal, Reveal::Shown | Reveal::Focused) {
            return true;
        }
        let _ = window.show();
        let _ = window.set_focus();
        return true;
    }
    let Some(shell) = app.try_state::<Shell>().map(|shell| shell.inner().clone()) else {
        return false;
    };
    let url = WebviewUrl::App("index.html?view=bubble".into());
    let built = WebviewWindowBuilder::new(app, BUBBLE, url)
        .title("Anyvox")
        .inner_size(WIDTH, HEIGHT)
        .decorations(false)
        .transparent(true)
        // The page draws the bubble's shadow; a system one would outline
        // the whole see-through window.
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        // Placed below, once built: hidden until then, so it never shows
        // at the default place first.
        .visible(false)
        .build();
    let window = match built {
        Ok(window) => window,
        Err(error) => {
            log::error!("bubble creation failed: {error}");
            return false;
        }
    };
    log::info!("bubble opened");
    // Its web view's browser process is Anyvox's own sound: declared again,
    // as it may be the only window, rebuilt after a failed web view.
    webview_process::declare_own(&window);
    // Reloaded, or rebuilt, if its web view fails.
    webview_recovery::watch(&window);
    bubble_fit::reset(app);
    place(app, &window);
    reveal::show(&window, reveal);
    let positions = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(position) => remember(&positions, *position),
        WindowEvent::Focused(false) => window_places::save(&positions),
        // A destroyed window can no longer unsubscribe by itself.
        WindowEvent::Destroyed => {
            release_page(&shell);
            bubble_fit::reset(&positions);
            log::info!("bubble closed");
        }
        _ => {}
    });
    true
}

/// Releases what the bubble's page owned, when it can no longer do it
/// itself (the window is destroyed, or its web view failed): its level
/// meters.
pub fn release_page(shell: &Shell) {
    let _ = shell.levels().unsubscribe(BUBBLE);
}

/// Closes the bubble, if shown, remembering where it was.
pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(BUBBLE) {
        if let Ok(position) = window.outer_position() {
            remember(app, position);
        }
        window_places::save(app);
        let _ = window.destroy();
    }
}

/// Remembers the bubble's place for a window at `position`, if the user
/// chose it; not while minimised (Windows then puts it far off the screens).
fn remember(app: &AppHandle, position: PhysicalPosition<i32>) {
    let minimised = app
        .get_webview_window(BUBBLE)
        .is_none_or(|window| window.is_minimized().unwrap_or(true));
    if minimised {
        return;
    }
    if let (Some(place), Some(memory)) = (
        bubble_fit::user_place(app, position),
        app.try_state::<BubblePosition>(),
    ) {
        memory.set(place);
    }
}

/// Puts the new, still hidden `window` where the user last left the bubble;
/// else (never moved, or left on a screen that is gone) at the top of the
/// main window's screen, in the middle.
fn place(app: &AppHandle, window: &WebviewWindow) {
    let size = window.outer_size().unwrap_or_default();
    let last = app
        .try_state::<BubblePosition>()
        .and_then(|memory| memory.get());
    if let Some(position) = last {
        let monitors = app.available_monitors().unwrap_or_default();
        let screens: Vec<Rect> = monitors.iter().map(screens::bounds).collect();
        let left = Rect::new(position.x, position.y, size.width, size.height);
        if placement::touches(left, &screens) {
            screens::move_to(window, position);
            return;
        }
        log::debug!("bubble place off screen: first place");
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
    let (x, y) = bubble_fit::first_place(size, screens::work_area(&monitor), scale);
    let first = PhysicalPosition::new(x, y);
    screens::move_to(window, first);
    // Read back: Windows may have put it elsewhere.
    bubble_fit::set_unplaced(app, window.outer_position().unwrap_or(first));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_position_is_remembered() {
        let memory = BubblePosition::default();
        assert_eq!(memory.get(), None);
        memory.set(PhysicalPosition::new(-40, 300));
        memory.set(PhysicalPosition::new(120, 80));
        assert_eq!(memory.get(), Some(PhysicalPosition::new(120, 80)));
    }
}
