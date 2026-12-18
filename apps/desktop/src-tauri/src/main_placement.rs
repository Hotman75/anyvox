//! Where the main window was and its size, so a main window recreated (back
//! from the bubble, reopened from the tray, next launch: see
//! [`crate::window_places`]) shows exactly there.

use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow};

use crate::placement::{self, Rect};
use crate::{main_fit, screens};

/// A place of the main window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// In physical pixels.
    pub rect: Rect,
    /// Display scale its size was read at.
    pub scale: f64,
}

impl Place {
    /// The same place, its size adapted to the display scale `scale` (the
    /// user may have changed it since).
    fn at_scale(self, scale: f64) -> Rect {
        let (width, height) =
            placement::rescaled((self.rect.width, self.rect.height), self.scale, scale);
        Rect::new(self.rect.x, self.rect.y, width, height)
    }
}

/// Last place of the main window.
#[derive(Debug, Default)]
pub struct MainPlacement(Mutex<Option<Place>>);

impl MainPlacement {
    /// The last place, if the main window was ever shown.
    pub fn get(&self) -> Option<Place> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remembers `place`.
    pub fn set(&self, place: Place) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(place);
    }
}

/// Remembers where `window` is, unless minimised or maximised (Windows
/// then reports a place the user did not choose); what its content added to
/// its height is left out.
pub fn remember<R: Runtime>(window: &WebviewWindow<R>) {
    let Some(memory) = window.try_state::<MainPlacement>() else {
        return;
    };
    if window.is_minimized().unwrap_or(true) || window.is_maximized().unwrap_or(true) {
        return;
    }
    let (Ok(position), Ok(size), Ok(scale)) = (
        window.outer_position(),
        window.inner_size(),
        window.scale_factor(),
    ) else {
        return;
    };
    if size.width == 0 || size.height == 0 {
        return;
    }
    let now = Rect::new(position.x, position.y, size.width, size.height);
    memory.set(Place {
        rect: main_fit::place_to_remember(window.app_handle(), now, scale),
        scale,
    });
}

/// Puts the new, still hidden `window` back where the main window last
/// was; in the middle of the main screen the first time, or if that place
/// is no longer on a screen.
pub fn restore<R: Runtime>(app: &AppHandle<R>, window: &WebviewWindow<R>) {
    main_fit::reset(app);
    let monitors = app.available_monitors().unwrap_or_default();
    let last = app
        .try_state::<MainPlacement>()
        .and_then(|memory| memory.get());
    let found = last.and_then(|place| {
        let areas: Vec<Rect> = monitors.iter().map(screens::work_area).collect();
        placement::main_area(place.rect, &areas)
            .map(|index| place.at_scale(monitors[index].scale_factor()))
    });
    let Some(target) = found.or_else(|| first_place(app, window)) else {
        return;
    };
    // Moved first: reaching a screen of another scale resizes the window,
    // the size set next wins.
    screens::move_to(window, PhysicalPosition::new(target.x, target.y));
    let _ = window.set_size(PhysicalSize::new(target.width, target.height));
}

/// The middle of the main screen, for a `window` never placed.
fn first_place<R: Runtime>(app: &AppHandle<R>, window: &WebviewWindow<R>) -> Option<Rect> {
    let monitor = app.primary_monitor().ok()??;
    let size = window.inner_size().ok()?;
    let scale = window.scale_factor().ok()?;
    let size = placement::rescaled((size.width, size.height), scale, monitor.scale_factor());
    Some(placement::centered(size, screens::work_area(&monitor)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_is_remembered() {
        let memory = MainPlacement::default();
        assert_eq!(memory.get(), None);
        let place = |x| Place {
            rect: Rect::new(x, 80, 400, 700),
            scale: 1.0,
        };
        memory.set(place(-40));
        memory.set(place(120));
        assert_eq!(memory.get(), Some(place(120)));
    }

    #[test]
    fn the_size_follows_a_changed_display_scale() {
        let place = Place {
            rect: Rect::new(120, 80, 360, 640),
            scale: 1.0,
        };
        assert_eq!(place.at_scale(1.0), place.rect);
        assert_eq!(place.at_scale(1.5), Rect::new(120, 80, 540, 960));
    }
}
