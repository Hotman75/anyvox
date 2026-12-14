//! Where the main window was and its size, kept in memory for the rest of
//! the run (not saved across restarts), so a main window recreated (back
//! from the bubble, reopened from the tray) shows exactly there.

use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow};

use crate::placement::{self, Rect};

/// Last place of the main window, in physical pixels.
#[derive(Debug, Default)]
pub struct MainPlacement(Mutex<Option<Rect>>);

impl MainPlacement {
    /// The last place, if the main window was shown during this run.
    pub fn get(&self) -> Option<Rect> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remembers `place`.
    pub fn set(&self, place: Rect) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(place);
    }
}

/// Remembers where `window` is, unless minimised or maximised (Windows
/// then reports a place the user did not choose).
pub fn remember<R: Runtime>(window: &WebviewWindow<R>) {
    let Some(memory) = window.try_state::<MainPlacement>() else {
        return;
    };
    if window.is_minimized().unwrap_or(true) || window.is_maximized().unwrap_or(true) {
        return;
    }
    let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) else {
        return;
    };
    if size.width == 0 || size.height == 0 {
        return;
    }
    memory.set(Rect::new(position.x, position.y, size.width, size.height));
}

/// Puts the new, still hidden `window` back where the main window last
/// was, if that place is still on a screen; else it keeps the default.
pub fn restore<R: Runtime>(app: &AppHandle<R>, window: &WebviewWindow<R>) {
    let Some(place) = app
        .try_state::<MainPlacement>()
        .and_then(|memory| memory.get())
    else {
        return;
    };
    let areas: Vec<Rect> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            Rect::new(
                area.position.x,
                area.position.y,
                area.size.width,
                area.size.height,
            )
        })
        .collect();
    if !placement::is_reachable(place, &areas) {
        log::debug!("main window place off screen: default place");
        return;
    }
    // Moved first: reaching a screen of another scale resizes the window,
    // the size set next wins.
    let _ = window.set_position(PhysicalPosition::new(place.x, place.y));
    let _ = window.set_size(PhysicalSize::new(place.width, place.height));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_is_remembered() {
        let memory = MainPlacement::default();
        assert_eq!(memory.get(), None);
        memory.set(Rect::new(-40, 300, 360, 600));
        memory.set(Rect::new(120, 80, 400, 700));
        assert_eq!(memory.get(), Some(Rect::new(120, 80, 400, 700)));
    }
}
