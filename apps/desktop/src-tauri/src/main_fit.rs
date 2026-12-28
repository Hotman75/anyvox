//! Size of the main window: at least the one the user gave it, more while
//! what it shows needs more, as far as its screen allows; the page scrolls
//! beyond that. Higher for a warning or the settings, wider for the panel
//! shown beside. It grows downwards and to the right, so nothing moves under
//! the pointer, and the other way only for lack of room.
//!
//! What was added is kept here, so the place remembered (see
//! [`crate::main_placement`]) is always the one the user gave the window.

use std::sync::{Mutex, PoisonError};

use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow,
};

use crate::arranged::is_arranged;
use crate::error::ShellError;
use crate::placement::Rect;
use crate::window::{MAIN, MAIN_MIN_HEIGHT, MAIN_WIDTH};
use crate::{main_placement, screens};

/// Largest height or added width the page may ask for, in logical pixels.
const MAX_SIZE: f64 = 4096.0;

/// Least height while a panel shows beside, in logical pixels.
const BESIDE_MIN_HEIGHT: f64 = 560.0;

/// Two sizes closer than this, in logical pixels, are the same one
/// (rounded at another display scale).
const SAME: f64 = 1.5;

/// What the page needs, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Asked {
    /// Height of what the page shows.
    height: f64,
    /// Width of the panel beside; 0 without one.
    beside: f64,
}

impl Asked {
    fn needed_height(self) -> f64 {
        let least = if self.beside > 0.0 {
            BESIDE_MIN_HEIGHT
        } else {
            MAIN_MIN_HEIGHT
        };
        self.height.max(least)
    }
}

/// One dimension (vertical or horizontal) of the last size given to the
/// window, and what the user had chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Side {
    /// Size given, in logical pixels: another one is the user's.
    given: f64,
    /// Size the user chose, in logical pixels.
    own: f64,
    /// Left or top edge the user chose, in physical pixels.
    own_start: i32,
}

/// The last place given to the window, and what the user had chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    across: Side,
    down: Side,
    /// Width added for the panel beside, in logical pixels.
    beside: f64,
    /// Top-left corner given, in physical pixels: elsewhere, the user has
    /// dragged the window since.
    at: (i32, i32),
}

impl Fit {
    /// The window goes from its own place `own` to `target`.
    fn new(own: Rect, target: Rect, beside: f64, scale: f64) -> Self {
        let side = |given: u32, own: u32, own_start: i32| Side {
            given: f64::from(given) / scale,
            own: f64::from(own) / scale,
            own_start,
        };
        Self {
            across: side(target.width, own.width, own.x),
            down: side(target.height, own.height, own.y),
            beside,
            at: (target.x, target.y),
        }
    }
}

/// How the main window is fitted at the moment.
#[derive(Debug, Default)]
pub struct MainFit(Mutex<State>);

#[derive(Clone, Copy, Debug, Default)]
struct State {
    asked: Asked,
    last: Option<Fit>,
    /// The window could not take what was asked yet.
    waiting: bool,
}

impl MainFit {
    fn get(&self) -> State {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

/// The place the user gave a window now at `window`, at the display scale
/// `scale`.
fn own_place(fit: Option<Fit>, window: Rect, scale: f64) -> Rect {
    let Some(fit) = fit else {
        return window;
    };
    let is_given = |now: u32, side: Side| (f64::from(now) / scale - side.given).abs() <= SAME;
    let physical = |size: f64| (size * scale).round() as u32;
    let (left, top) = if fit.at == (window.x, window.y) {
        (fit.across.own_start, fit.down.own_start)
    } else {
        (window.x, window.y)
    };
    let width = if is_given(window.width, fit.across) {
        physical(fit.across.own)
    } else {
        // Resized with the panel beside: its width is not the user's.
        window
            .width
            .saturating_sub(physical(fit.beside))
            .max(physical(MAIN_WIDTH).min(window.width))
    };
    let height = if is_given(window.height, fit.down) {
        physical(fit.down.own)
    } else {
        window.height
    };
    Rect::new(left, top, width, height)
}

/// Where one dimension of a window goes to be `needed` long, from its own
/// `start` and `size`, on a screen from `area_start`, `area_size` long.
/// Never smaller than its own size; grows no longer than the screen. `now`
/// is its start and size at present, with what was added to them.
fn fitted_side(
    (start, size): (i32, u32),
    now: (i32, u32),
    needed: u32,
    (area_start, area_size): (i32, u32),
) -> (i32, u32) {
    let length = needed.min(area_size).max(size);
    let end = |start: i32, size: u32| i64::from(start) + i64::from(size);
    // A window the user left partly off the screen is not pulled back.
    let furthest = end(area_start, area_size)
        .max(end(start, size))
        .max(end(now.0, now.1));
    let over = (end(start, length) - furthest).max(0);
    let moved = i32::try_from(i64::from(start) - over).unwrap_or(start);
    (moved, length)
}

/// Where a window whose own place is `own` goes to be `height` high and
/// `beside` wider, from `now`, on a screen of work area `area`.
fn fitted(own: Rect, now: Rect, height: u32, beside: u32, area: Rect) -> Rect {
    let wide = own.width.saturating_add(beside);
    let (x, width) = fitted_side(
        (own.x, own.width),
        (now.x, now.width),
        wide,
        (area.x, area.width),
    );
    let (y, height) = fitted_side(
        (own.y, own.height),
        (now.y, now.height),
        height,
        (area.y, area.height),
    );
    Rect::new(x, y, width, height)
}

/// The place to remember for a main window now at `window`.
pub fn place_to_remember<R: Runtime>(app: &AppHandle<R>, window: Rect, scale: f64) -> Rect {
    let fit = app
        .try_state::<MainFit>()
        .and_then(|memory| memory.get().last);
    own_place(fit, window, scale)
}

/// Forgets what was added (a new main window opens at its own place).
pub fn reset<R: Runtime>(app: &AppHandle<R>) {
    if let Some(memory) = app.try_state::<MainFit>() {
        memory.update(|state| *state = State::default());
    }
}

/// Whether the size of `window` is Windows' for now: minimised, maximised
/// or arranged on a side of the screen.
fn is_held<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    window.is_minimized().unwrap_or(true)
        || window.is_maximized().unwrap_or(true)
        || is_arranged(window)
}

/// Gives the window the size it could not take earlier, if one waits and
/// it can now: called when its size changes. Later, not in the middle of
/// that change, but on the main thread as the page's own requests: two at
/// once would take the size added by one for the user's.
pub fn resume(app: &AppHandle) {
    let waits = |app: &AppHandle| {
        app.try_state::<MainFit>()
            .is_some_and(|memory| memory.get().waiting)
    };
    if !waits(app) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if waits(&handle)
                && let Some(window) = handle.get_webview_window(MAIN)
            {
                apply(&handle, &window);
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
    if height <= 0.0 {
        return Err(ShellError::InvalidArgument);
    }
    ask(app, window, height, |asked| asked.height = height)
}

/// Makes the main window `beside` logical pixels wider than the user made
/// it, for a panel beside what it shows; 0 without one. Later (see
/// [`resume`]) if Windows holds its size for now.
pub fn widen<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    beside: f64,
) -> Result<(), ShellError> {
    ask(app, window, beside, |asked| asked.beside = beside)
}

fn ask<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    size: f64,
    change: impl FnOnce(&mut Asked),
) -> Result<(), ShellError> {
    if window.label() != MAIN || !(0.0..=MAX_SIZE).contains(&size) {
        return Err(ShellError::InvalidArgument);
    }
    if let Some(memory) = app.try_state::<MainFit>() {
        memory.update(|state| change(&mut state.asked));
        apply(app, window);
    }
    Ok(())
}

/// Gives the main window the size asked for.
fn apply<R: Runtime>(app: &AppHandle<R>, window: &WebviewWindow<R>) {
    let Some(memory) = app.try_state::<MainFit>() else {
        return;
    };
    let held = is_held(window);
    memory.update(|state| state.waiting = held);
    if held {
        return;
    }
    let (Ok(position), Ok(size), Ok(scale), Ok(Some(monitor))) = (
        window.outer_position(),
        window.inner_size(),
        window.scale_factor(),
        window.current_monitor(),
    ) else {
        return;
    };
    let State { asked, last, .. } = memory.get();
    let now = Rect::new(position.x, position.y, size.width, size.height);
    let own = own_place(last, now, scale);
    // At most `MAX_SIZE` times the scale: within `u32`.
    let physical = |size: f64| (size * scale).ceil() as u32;
    let area = screens::work_area(&monitor);
    let target = fitted(
        own,
        now,
        physical(asked.needed_height()),
        physical(asked.beside),
        area,
    );
    // Set first: the events of the change are read with it.
    memory.update(|state| state.last = Some(Fit::new(own, target, asked.beside, scale)));
    if last.map_or(0.0, |fit| fit.beside) != asked.beside {
        let least = (MAIN_WIDTH + asked.beside).min(f64::from(area.width) / scale);
        let _ = window.set_min_size(Some(LogicalSize::new(least, MAIN_MIN_HEIGHT)));
    }
    if (target.x, target.y) != (now.x, now.y) {
        let _ = window.set_position(PhysicalPosition::new(target.x, target.y));
    }
    if (target.width, target.height) != (now.width, now.height) {
        let _ = window.set_size(PhysicalSize::new(target.width, target.height));
    }
    // An event between the move and the new size may have read a mix.
    main_placement::remember(window);
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1920, 1040);

    fn fit_of(own: Rect, target: Rect, scale: f64) -> Option<Fit> {
        Some(Fit::new(own, target, 0.0, scale))
    }

    #[test]
    fn a_window_grows_downwards_and_keeps_its_own_place() {
        let own = Rect::new(300, 100, 360, 520);
        let target = fitted(own, own, 700, 0, AREA);
        assert_eq!(target, Rect::new(300, 100, 360, 700));
        assert_eq!(own_place(fit_of(own, target, 1.0), target, 1.0), own);
    }

    #[test]
    fn a_window_low_on_the_screen_grows_upwards() {
        let own = Rect::new(300, 500, 360, 520);
        let target = fitted(own, own, 700, 0, AREA);
        assert_eq!(target, Rect::new(300, 340, 360, 700));
        assert_eq!(own_place(fit_of(own, target, 1.0), target, 1.0), own);
    }

    #[test]
    fn the_screen_limits_the_height() {
        let own = Rect::new(300, 100, 360, 520);
        assert_eq!(
            fitted(own, own, 2000, 0, AREA),
            Rect::new(300, 0, 360, 1040)
        );
    }

    #[test]
    fn a_window_made_higher_by_the_user_stays_so() {
        let own = Rect::new(300, 100, 360, 800);
        assert_eq!(fitted(own, own, 600, 0, AREA), own);
    }

    #[test]
    fn a_window_left_partly_below_the_screen_is_not_pulled_back() {
        let own = Rect::new(300, 900, 360, 520);
        assert_eq!(fitted(own, own, 520, 0, AREA), own);
    }

    #[test]
    fn a_window_dragged_or_resized_since_gives_its_new_place() {
        let own = Rect::new(300, 500, 360, 520);
        let target = fitted(own, own, 700, 0, AREA);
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
        let fit = fit_of(own, fitted(own, own, 701, 0, AREA), 1.0);
        let moved = Rect::new(2000, 100, 540, 1052);
        assert_eq!(own_place(fit, moved, 1.5), Rect::new(2000, 100, 540, 780));
    }

    #[test]
    fn a_panel_widens_to_the_right_and_leaves_the_own_place() {
        let own = Rect::new(300, 100, 360, 520);
        let target = fitted(own, own, 560, 360, AREA);
        assert_eq!(target, Rect::new(300, 100, 720, 560));
        let fit = Some(Fit::new(own, target, 360.0, 1.0));
        assert_eq!(own_place(fit, target, 1.0), own);
    }

    #[test]
    fn a_panel_near_the_right_edge_moves_the_window_left_and_back() {
        let own = Rect::new(1500, 100, 360, 520);
        let target = fitted(own, own, 560, 360, AREA);
        assert_eq!(target, Rect::new(1200, 100, 720, 560));
        let fit = Some(Fit::new(own, target, 360.0, 1.0));
        assert_eq!(own_place(fit, target, 1.0), own);
    }

    #[test]
    fn a_wide_window_left_partly_off_the_screen_is_not_pulled_back() {
        let own = Rect::new(300, 100, 360, 520);
        let fit = Some(Fit::new(own, fitted(own, own, 560, 360, AREA), 360.0, 1.0));
        let dragged = Rect::new(1400, 100, 720, 560);
        let place = own_place(fit, dragged, 1.0);
        assert_eq!(place, Rect::new(1400, 100, 360, 520));
        let target = fitted(place, dragged, 600, 360, AREA);
        assert_eq!(target, Rect::new(1400, 100, 720, 600));
    }

    #[test]
    fn a_width_chosen_with_the_panel_is_kept_without_it() {
        let own = Rect::new(300, 100, 360, 520);
        let fit = Some(Fit::new(own, fitted(own, own, 560, 360, AREA), 360.0, 1.0));
        let wider = Rect::new(300, 100, 900, 560);
        assert_eq!(own_place(fit, wider, 1.0).width, 540);
    }

    #[test]
    fn a_panel_needs_a_higher_window() {
        let asked = |beside| Asked {
            height: 500.0,
            beside,
        };
        assert_eq!(asked(0.0).needed_height(), 500.0);
        assert_eq!(asked(360.0).needed_height(), BESIDE_MIN_HEIGHT);
    }
}
