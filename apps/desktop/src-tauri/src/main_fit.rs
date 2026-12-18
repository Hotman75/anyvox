//! Height of the main window: at least the one the user gave it, more while
//! what it shows needs more (a warning, the settings), as far as its screen
//! allows; the page scrolls beyond that. It grows downwards, so nothing
//! moves under the pointer, and upwards only for lack of room below.
//!
//! What was added is kept here, so the place remembered (see
//! [`crate::main_placement`]) is always the one the user gave the window.

use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow};

use crate::arranged::is_arranged;
use crate::error::ShellError;
use crate::placement::Rect;
use crate::window::{MAIN, MAIN_MIN_HEIGHT};
use crate::{main_placement, screens};

/// Largest height the page may ask for, in logical pixels.
const MAX_HEIGHT: f64 = 4096.0;

/// Two heights closer than this, in logical pixels, are the same one
/// (rounded at another display scale).
const SAME: f64 = 1.5;

/// The last height given to the window, and what the user had chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    /// Height given, in logical pixels: another one is the user's.
    height: f64,
    /// Height the user chose, in logical pixels.
    own_height: f64,
    /// Top-left corner given, in physical pixels: elsewhere, the user has
    /// dragged the window since.
    at: (i32, i32),
    /// Top edge the user chose.
    own_top: i32,
}

/// How the main window is fitted at the moment.
#[derive(Debug, Default)]
pub struct MainFit {
    last: Mutex<Option<Fit>>,
    /// Height asked for while the window could not take it.
    waiting: Mutex<Option<f64>>,
}

impl MainFit {
    fn get(&self) -> Option<Fit> {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, fit: Option<Fit>) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = fit;
    }

    fn wait(&self, height: Option<f64>) {
        *self.waiting.lock().unwrap_or_else(PoisonError::into_inner) = height;
    }

    fn waiting(&self) -> Option<f64> {
        *self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The place the user gave a window now at `window`, at the display scale
/// `scale`.
fn own_place(fit: Option<Fit>, window: Rect, scale: f64) -> Rect {
    let Some(fit) = fit else {
        return window;
    };
    let top = if fit.at == (window.x, window.y) {
        fit.own_top
    } else {
        window.y
    };
    let height = if (f64::from(window.height) / scale - fit.height).abs() <= SAME {
        (fit.own_height * scale).round() as u32
    } else {
        window.height
    };
    Rect::new(window.x, top, window.width, height)
}

/// Where a window whose own place is `own` goes to be `needed` high, on a
/// screen of work area `area`. Never smaller than its own height; grows no
/// higher than the screen.
fn fitted(own: Rect, needed: u32, area: Rect) -> Rect {
    let height = needed.min(area.height).max(own.height);
    let bottom = |top: i32, height: u32| i64::from(top) + i64::from(height);
    // A window the user left partly below the screen is not pulled back.
    let lowest = bottom(area.y, area.height).max(bottom(own.y, own.height));
    let over = (bottom(own.y, height) - lowest).max(0);
    let top = i32::try_from(i64::from(own.y) - over).unwrap_or(own.y);
    Rect::new(own.x, top, own.width, height)
}

/// The place to remember for a main window now at `window`.
pub fn place_to_remember<R: Runtime>(app: &AppHandle<R>, window: Rect, scale: f64) -> Rect {
    let fit = app.try_state::<MainFit>().and_then(|memory| memory.get());
    own_place(fit, window, scale)
}

/// Forgets what was added (a new main window opens at its own place).
pub fn reset<R: Runtime>(app: &AppHandle<R>) {
    if let Some(memory) = app.try_state::<MainFit>() {
        memory.set(None);
        memory.wait(None);
    }
}

/// Whether the size of `window` is Windows' for now: minimised, maximised
/// or arranged on a side of the screen.
fn is_held<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    window.is_minimized().unwrap_or(true)
        || window.is_maximized().unwrap_or(true)
        || is_arranged(window)
}

/// Gives the window the height it could not take earlier, if one waits and
/// it can now: called when its size changes. Later, not in the middle of
/// that change, but on the main thread as the page's own requests: two at
/// once would take the height added by one for the user's.
pub fn resume(app: &AppHandle) {
    if app
        .try_state::<MainFit>()
        .is_none_or(|memory| memory.waiting().is_none())
    {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let waiting = handle
                .try_state::<MainFit>()
                .and_then(|memory| memory.waiting());
            if let (Some(height), Some(window)) = (waiting, handle.get_webview_window(MAIN)) {
                let _ = fit(&handle, &window, height);
            }
        });
    });
}

/// Makes the main window `height` logical pixels high, or as high as the
/// user made it if that is more; later (see [`resume`]) if Windows holds its
/// size for now.
pub fn fit<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    height: f64,
) -> Result<(), ShellError> {
    if window.label() != MAIN || !height.is_finite() || height <= 0.0 || height > MAX_HEIGHT {
        return Err(ShellError::InvalidArgument);
    }
    let Some(memory) = app.try_state::<MainFit>() else {
        return Ok(());
    };
    if is_held(window) {
        memory.wait(Some(height));
        return Ok(());
    }
    memory.wait(None);
    let (Ok(position), Ok(size), Ok(scale), Ok(Some(monitor))) = (
        window.outer_position(),
        window.inner_size(),
        window.scale_factor(),
        window.current_monitor(),
    ) else {
        return Ok(());
    };
    let now = Rect::new(position.x, position.y, size.width, size.height);
    let own = own_place(memory.get(), now, scale);
    // At most `MAX_HEIGHT` times the scale: within `u32`.
    let needed = (height.max(MAIN_MIN_HEIGHT) * scale).ceil() as u32;
    let target = fitted(own, needed, screens::work_area(&monitor));
    // Set first: the events of the change are read with it.
    memory.set(Some(Fit {
        height: f64::from(target.height) / scale,
        own_height: f64::from(own.height) / scale,
        at: (target.x, target.y),
        own_top: own.y,
    }));
    if (target.x, target.y) != (now.x, now.y) {
        let _ = window.set_position(PhysicalPosition::new(target.x, target.y));
    }
    if target.height != now.height {
        let _ = window.set_size(PhysicalSize::new(target.width, target.height));
    }
    // An event between the move and the new size may have read a mix.
    main_placement::remember(window);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1920, 1040);

    fn fit_of(own: Rect, target: Rect, scale: f64) -> Option<Fit> {
        Some(Fit {
            height: f64::from(target.height) / scale,
            own_height: f64::from(own.height) / scale,
            at: (target.x, target.y),
            own_top: own.y,
        })
    }

    #[test]
    fn a_window_grows_downwards_and_keeps_its_own_place() {
        let own = Rect::new(300, 100, 360, 520);
        let target = fitted(own, 700, AREA);
        assert_eq!(target, Rect::new(300, 100, 360, 700));
        assert_eq!(own_place(fit_of(own, target, 1.0), target, 1.0), own);
    }

    #[test]
    fn a_window_low_on_the_screen_grows_upwards() {
        let own = Rect::new(300, 500, 360, 520);
        let target = fitted(own, 700, AREA);
        assert_eq!(target, Rect::new(300, 340, 360, 700));
        assert_eq!(own_place(fit_of(own, target, 1.0), target, 1.0), own);
    }

    #[test]
    fn the_screen_limits_the_height() {
        let own = Rect::new(300, 100, 360, 520);
        assert_eq!(fitted(own, 2000, AREA), Rect::new(300, 0, 360, 1040));
    }

    #[test]
    fn a_window_made_higher_by_the_user_stays_so() {
        let own = Rect::new(300, 100, 360, 800);
        assert_eq!(fitted(own, 600, AREA), own);
    }

    #[test]
    fn a_window_left_partly_below_the_screen_is_not_pulled_back() {
        let own = Rect::new(300, 900, 360, 520);
        assert_eq!(fitted(own, 520, AREA), own);
    }

    #[test]
    fn a_window_dragged_or_resized_since_gives_its_new_place() {
        let own = Rect::new(300, 500, 360, 520);
        let target = fitted(own, 700, AREA);
        let fit = fit_of(own, target, 1.0);
        // Dragged: its own height is still the one to keep.
        let dragged = Rect::new(50, 60, 360, 700);
        assert_eq!(own_place(fit, dragged, 1.0), Rect::new(50, 60, 360, 520));
        let resized = Rect::new(50, 60, 360, 650);
        assert_eq!(own_place(fit, resized, 1.0), resized);
    }

    #[test]
    fn the_added_height_is_known_at_another_display_scale() {
        let own = Rect::new(300, 100, 360, 520);
        let fit = fit_of(own, fitted(own, 701, AREA), 1.0);
        let moved = Rect::new(2000, 100, 540, 1052);
        assert_eq!(own_place(fit, moved, 1.5), Rect::new(2000, 100, 540, 780));
    }
}
