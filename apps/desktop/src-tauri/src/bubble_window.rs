//! Floating bubble: a small frameless window kept above the others, that
//! replaces the main window while the engine goes on. The page sizes the
//! window to the bubble; it is moved by dragging it.
//!
//! Its last position is kept in memory for the rest of the run (not saved
//! across restarts): the bubble's own, even while the window is raised to
//! show the language panel above it (see [`crate::bubble_fit`]).

use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::bubble_fit;
use crate::shell::Shell;
use crate::window::MAIN;

/// Label of the bubble window.
pub const BUBBLE: &str = "bubble";

/// First size, in logical pixels, before the page fits the window to the
/// bubble (bubble plus the margin left for its shadow).
const WIDTH: f64 = 420.0;
const HEIGHT: f64 = 64.0;

/// Where the bubble was last, in physical pixels.
#[derive(Debug, Default)]
pub struct BubblePosition(Mutex<Option<PhysicalPosition<i32>>>);

impl BubblePosition {
    /// The last position, if the bubble was shown during this run.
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
    if let Some(window) = app.get_webview_window(BUBBLE) {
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
    bubble_fit::reset(app);
    if let Some(position) = start_position(app) {
        let _ = window.set_position(position);
    }
    let _ = window.show();
    let positions = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(position) => {
            if let Some(memory) = positions.try_state::<BubblePosition>() {
                memory.set(bubble_fit::bubble_place(&positions, *position));
            }
        }
        // A destroyed window can no longer unsubscribe by itself.
        WindowEvent::Destroyed => {
            let _ = shell.levels().unsubscribe(BUBBLE);
            bubble_fit::reset(&positions);
            log::info!("bubble closed");
        }
        _ => {}
    });
    true
}

/// Closes the bubble, if shown, remembering where it was.
pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(BUBBLE) {
        if let (Ok(position), Some(memory)) =
            (window.outer_position(), app.try_state::<BubblePosition>())
        {
            memory.set(bubble_fit::bubble_place(app, position));
        }
        let _ = window.destroy();
    }
}

/// Last place of the bubble, else the top-left corner of the main window.
fn start_position(app: &AppHandle) -> Option<PhysicalPosition<i32>> {
    app.try_state::<BubblePosition>()
        .and_then(|memory| memory.get())
        .or_else(|| {
            app.get_webview_window(MAIN)
                .and_then(|main| main.outer_position().ok())
        })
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
