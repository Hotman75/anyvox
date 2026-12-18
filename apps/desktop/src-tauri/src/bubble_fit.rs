//! Size of the bubble window, and its lift: with no room under the bubble,
//! its language panel opens above it, so the window grows upwards (raised
//! by the panel's height while the bubble stays put) and comes back down
//! once the panel closes. Grown past an edge of its screen, the window is
//! moved back inside, and returns where it was once it is small enough.
//!
//! Both moves are kept here, so the bubble's remembered place (see
//! [`crate::bubble_window::BubblePosition`]) is always the one the user gave
//! it, never the moved window's. Until the user has given it one, it opens at
//! the top of the screen, in the middle: centred once its width is known
//! (the page's first fit), then left there, so that nothing moves under the
//! pointer when its width changes.

use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, Runtime, WebviewWindow};

use crate::bubble_window::BUBBLE;
use crate::error::ShellError;
use crate::placement::{self, Rect};
use crate::screens::work_area;

/// Largest side the page may ask for, in logical pixels.
const MAX_SIDE: f64 = 4096.0;

/// See-through margin around the bubble (its shadow), in logical pixels, the
/// page's `MARGIN`: allowed past the edge, so a bubble can touch it.
const SHADOW: f64 = 10.0;

/// Gap between the top of the screen and a bubble never moved, in logical
/// pixels.
const TOP_GAP: f64 = 8.0;

/// Who chose the bubble's place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Origin {
    /// The user.
    #[default]
    User,
    /// Nobody: put at the top of the screen, its width not known yet.
    ToCentre,
    /// Nobody: centred at the top of the screen.
    Centred,
}

/// Where the window was put, compared with where the user left the bubble,
/// in physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Offset {
    /// How far the window is raised above the bubble.
    lift: i32,
    /// From the moved window to the place the user gave it.
    back: (i32, i32),
    /// Where the window was moved to; elsewhere, the user has dragged it
    /// since, and that place is the one to keep.
    moved_to: Option<(i32, i32)>,
    /// Who chose the place, as long as the window is still at `moved_to`.
    origin: Origin,
}

impl Offset {
    /// The bubble's own place, for a window at `(x, y)`.
    fn home(self, (x, y): (i32, i32)) -> (i32, i32) {
        let back = if self.moved_to == Some((x, y)) {
            self.back
        } else {
            (0, 0)
        };
        (
            x.saturating_add(back.0),
            y.saturating_add(back.1).saturating_add(self.lift),
        )
    }

    /// A window just opened at `place` because the user never chose one.
    fn unplaced(place: (i32, i32)) -> Self {
        Self {
            moved_to: Some(place),
            origin: Origin::ToCentre,
            ..Self::default()
        }
    }

    /// Who chose the place of a window at `at`: the user as soon as it has
    /// been dragged.
    fn origin_at(self, at: (i32, i32)) -> Origin {
        if self.moved_to == Some(at) {
            self.origin
        } else {
            Origin::User
        }
    }

    /// Where a window of `size` goes, raised by `lift` above the bubble at
    /// `home` and kept inside `area` if known, and what to remember of it.
    fn placed(home: (i32, i32), size: (u32, u32), lift: i32, area: Option<Rect>) -> (Rect, Self) {
        let wanted = Rect::new(home.0, home.1.saturating_sub(lift), size.0, size.1);
        let target = area.map_or(wanted, |area| placement::kept_inside(wanted, area));
        let offset = Self {
            lift,
            back: (
                wanted.x.saturating_sub(target.x),
                wanted.y.saturating_sub(target.y),
            ),
            moved_to: Some((target.x, target.y)),
            origin: Origin::User,
        };
        (target, offset)
    }
}

/// How the bubble window is moved at the moment.
#[derive(Debug, Default)]
pub struct BubbleLift(Mutex<Offset>);

impl BubbleLift {
    fn get(&self) -> Offset {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, offset: Offset) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = offset;
    }
}

/// Room around the bubble in its screen's work area, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BubbleRoom {
    /// Between the top of the work area and the bubble.
    pub above: f64,
    /// Between the bubble and the bottom of the work area.
    pub below: f64,
}

/// Where the user left the bubble, for a window at `window` (top-left
/// corner); `None` while it is where Anyvox put it.
pub fn user_place<R: Runtime>(
    app: &AppHandle<R>,
    window: PhysicalPosition<i32>,
) -> Option<PhysicalPosition<i32>> {
    let offset = offset(app);
    let at = (window.x, window.y);
    (offset.origin_at(at) == Origin::User).then(|| {
        let (x, y) = offset.home(at);
        PhysicalPosition::new(x, y)
    })
}

/// Where a bubble window of `size` (physical pixels) that the user never
/// placed goes in `area`, at the display scale `scale`: the bubble itself
/// `TOP_GAP` under the edge, its see-through margin not counted.
pub fn first_place(size: (u32, u32), area: Rect, scale: f64) -> (i32, i32) {
    let gap = ((TOP_GAP - SHADOW) * scale).round() as i32;
    let place = placement::top_centered(size, area, gap);
    (place.x, place.y)
}

/// Tells that the window was just opened at [`first_place`], its top-left
/// corner at `window`: centred again at the first fit, and not remembered
/// as the user's choice.
pub fn set_unplaced<R: Runtime>(app: &AppHandle<R>, window: PhysicalPosition<i32>) {
    if let Some(memory) = app.try_state::<BubbleLift>() {
        memory.set(Offset::unplaced((window.x, window.y)));
    }
}

/// How the window is moved at the moment.
fn offset<R: Runtime>(app: &AppHandle<R>) -> Offset {
    app.try_state::<BubbleLift>()
        .map_or_else(Offset::default, |memory| memory.get())
}

/// Forgets the moves (the bubble window is gone).
pub fn reset<R: Runtime>(app: &AppHandle<R>) {
    if let Some(lift) = app.try_state::<BubbleLift>() {
        lift.set(Offset::default());
    }
}

/// Whether a size sent by the page is usable.
fn is_side(value: f64) -> bool {
    value.is_finite() && value > 0.0 && value <= MAX_SIDE
}

/// A side of the window in physical pixels, rounded up (at most `MAX_SIDE`
/// times the scale: within `u32`).
fn physical_side(logical: f64, scale: f64) -> u32 {
    (logical * scale).ceil() as u32
}

/// `area` with the bubble's see-through margin added on each side.
fn with_shadow(area: Rect, scale: f64) -> Rect {
    let margin = (SHADOW * scale).floor() as i32;
    Rect::new(
        area.x.saturating_sub(margin),
        area.y.saturating_sub(margin),
        area.width.saturating_add_signed(2 * margin),
        area.height.saturating_add_signed(2 * margin),
    )
}

/// Sizes the bubble window to `width` × `height` and raises it `lift` above
/// the bubble (all in logical pixels); a lift of zero puts it back. The
/// window is moved, if it must, so the bubble and its panel lie entirely on
/// their screen.
pub fn fit<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    width: f64,
    height: f64,
    lift: f64,
) -> Result<(), ShellError> {
    if window.label() != BUBBLE
        || !is_side(width)
        || !is_side(height)
        || !lift.is_finite()
        || lift < 0.0
        || lift >= height
    {
        return Err(ShellError::InvalidArgument);
    }
    // Moved before it is resized: a window that grows is never seen past
    // the edge of the screen. Not while minimised: Windows then puts it far
    // off the screens.
    if !window.is_minimized().unwrap_or(false)
        && let (Some(memory), Ok(scale), Ok(position)) = (
            app.try_state::<BubbleLift>(),
            window.scale_factor(),
            window.outer_position(),
        )
    {
        // At most `MAX_SIDE` times the scale: within `i32`.
        let lift = (lift * scale).round() as i32;
        let area = window
            .current_monitor()
            .ok()
            .flatten()
            .map(|monitor| work_area(&monitor));
        let at = (position.x, position.y);
        let size = (physical_side(width, scale), physical_side(height, scale));
        let before = memory.get();
        let (home, origin) = match (before.origin_at(at), area) {
            (Origin::ToCentre, Some(area)) => (first_place(size, area, scale), Origin::Centred),
            (origin, _) => (before.home(at), origin),
        };
        let inside = area.map(|area| with_shadow(area, scale));
        let (target, offset) = Offset::placed(home, size, lift, inside);
        let offset = Offset { origin, ..offset };
        // Set first: the move it causes is remembered at the bubble's place.
        memory.set(offset);
        if (target.x, target.y) != (position.x, position.y) {
            let _ = window.set_position(PhysicalPosition::new(target.x, target.y));
        }
    }
    let _ = window.set_size(LogicalSize::new(width, height));
    Ok(())
}

/// Room above and below the bubble (not counting the raised part of the
/// window), in its screen's work area; `None` when the screen is unknown.
pub fn room<R: Runtime>(app: &AppHandle<R>, window: &WebviewWindow<R>) -> Option<BubbleRoom> {
    let position = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
    let monitor = window.current_monitor().ok()??;
    let lift = offset(app).lift;
    // Where the bubble is seen, moved back inside the screen or not.
    let top = position.y.saturating_add(lift);
    let height = size.height.saturating_sub(u32::try_from(lift).unwrap_or(0));
    let (above, below) = placement::room_around(
        Rect::new(position.x, top, size.width, height),
        work_area(&monitor),
    );
    let scale = monitor.scale_factor();
    Some(BubbleRoom {
        above: f64::from(above) / scale,
        below: f64::from(below) / scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1920, 1040);

    #[test]
    fn a_raised_window_leaves_the_bubble_in_place() {
        let (target, offset) = Offset::placed((700, 900), (480, 400), 320, Some(AREA));
        assert_eq!((target.x, target.y), (700, 580));
        assert_eq!(offset.home((700, 580)), (700, 900));
        // Dragged while raised: the lift still counts.
        assert_eq!(offset.home((100, 200)), (100, 520));
    }

    #[test]
    fn a_window_moved_back_inside_returns_once_smaller() {
        let (grown, offset) = Offset::placed((1600, 500), (480, 64), 0, Some(AREA));
        assert_eq!((grown.x, grown.y), (1440, 500));
        let home = offset.home((grown.x, grown.y));
        assert_eq!(home, (1600, 500));
        let (shrunk, _) = Offset::placed(home, (300, 64), 0, Some(AREA));
        assert_eq!((shrunk.x, shrunk.y), (1600, 500));
    }

    #[test]
    fn a_window_dragged_after_it_was_moved_stays_there() {
        let (_, offset) = Offset::placed((1600, 500), (480, 64), 0, Some(AREA));
        assert_eq!(offset.home((1000, 300)), (1000, 300));
    }

    #[test]
    fn the_first_place_is_the_users_only_once_dragged() {
        let offset = Offset::unplaced((750, -2));
        assert_eq!(offset.origin_at((750, -2)), Origin::ToCentre);
        assert_eq!(offset.origin_at((751, -2)), Origin::User);
        // A place the user gave stays theirs wherever the window is moved.
        let (_, offset) = Offset::placed((1600, 500), (480, 64), 0, Some(AREA));
        assert_eq!(offset.origin_at((1440, 500)), Origin::User);
    }

    #[test]
    fn a_bubble_never_moved_shows_just_under_the_top_edge() {
        // The window's margin (10) passes the edge, the bubble is 8 under it.
        assert_eq!(first_place((420, 64), AREA, 1.0), (750, -2));
        assert_eq!(first_place((630, 96), AREA, 1.5), (645, -3));
        // Not moved back inside: the margin may pass the edge.
        let inside = with_shadow(AREA, 1.0);
        let (target, _) = Offset::placed((750, -2), (420, 64), 0, Some(inside));
        assert_eq!((target.x, target.y), (750, -2));
    }

    #[test]
    fn the_shadow_may_pass_the_edge() {
        let area = with_shadow(AREA, 1.5);
        assert_eq!(area, Rect::new(-15, -15, 1950, 1070));
        let (target, _) = Offset::placed((-15, -15), (480, 64), 0, Some(area));
        assert_eq!((target.x, target.y), (-15, -15));
    }

    #[test]
    fn only_usable_sizes_pass() {
        assert!(is_side(64.0));
        assert!(!is_side(0.0));
        assert!(!is_side(-5.0));
        assert!(!is_side(f64::NAN));
        assert!(!is_side(f64::INFINITY));
        assert!(!is_side(MAX_SIDE + 1.0));
    }

    #[test]
    fn sides_are_rounded_up_to_whole_pixels() {
        assert_eq!(physical_side(420.0, 1.0), 420);
        assert_eq!(physical_side(421.0, 1.25), 527);
    }

    #[test]
    fn the_room_is_sent_as_json() {
        let room = BubbleRoom {
            above: 12.0,
            below: 300.5,
        };
        assert_eq!(
            serde_json::to_string(&room).unwrap(),
            r#"{"above":12.0,"below":300.5}"#
        );
    }
}
