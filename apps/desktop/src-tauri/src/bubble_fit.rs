//! Size of the bubble window, and its lift: with no room under the bubble,
//! its language panel opens above it, so the window grows upwards (raised
//! by the panel's height while the bubble stays put) and comes back down
//! once the panel closes.
//!
//! The lift is kept here, so the bubble's remembered place (see
//! [`crate::bubble_window::BubblePosition`]) is always the bubble's own,
//! never the raised window's.

use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, Runtime, WebviewWindow};

use crate::bubble_window::BUBBLE;
use crate::error::ShellError;
use crate::placement::{self, Rect};

/// Largest side the page may ask for, in logical pixels.
const MAX_SIDE: f64 = 4096.0;

/// How far the bubble window is raised above the bubble, in physical pixels.
#[derive(Debug, Default)]
pub struct BubbleLift(Mutex<i32>);

impl BubbleLift {
    /// The current lift.
    pub fn get(&self) -> i32 {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets the lift.
    pub fn set(&self, lift: i32) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = lift;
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

/// Where the bubble itself is, for a window at `window` (top-left corner).
pub fn bubble_place<R: Runtime>(
    app: &AppHandle<R>,
    window: PhysicalPosition<i32>,
) -> PhysicalPosition<i32> {
    let lift = app.try_state::<BubbleLift>().map_or(0, |lift| lift.get());
    PhysicalPosition::new(window.x, window.y.saturating_add(lift))
}

/// Forgets the lift (the bubble window is gone).
pub fn reset<R: Runtime>(app: &AppHandle<R>) {
    if let Some(lift) = app.try_state::<BubbleLift>() {
        lift.set(0);
    }
}

/// Whether a size sent by the page is usable.
fn is_side(value: f64) -> bool {
    value.is_finite() && value > 0.0 && value <= MAX_SIDE
}

/// Sizes the bubble window to `width` × `height` and raises it `lift` above
/// the bubble (all in logical pixels); a lift of zero puts it back.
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
    if let (Some(memory), Ok(scale), Ok(position)) = (
        app.try_state::<BubbleLift>(),
        window.scale_factor(),
        window.outer_position(),
    ) {
        // At most `MAX_SIDE` times the scale: within `i32`.
        let wanted = (lift * scale).round() as i32;
        let before = memory.get();
        if wanted != before {
            // Set first: the move it causes is remembered at the bubble's place.
            memory.set(wanted);
            let y = position.y.saturating_add(before).saturating_sub(wanted);
            let _ = window.set_position(PhysicalPosition::new(position.x, y));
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
    let lift = app.try_state::<BubbleLift>().map_or(0, |lift| lift.get());
    let top = bubble_place(app, position).y;
    let height = size.height.saturating_sub(u32::try_from(lift).unwrap_or(0));
    let area = monitor.work_area();
    let (above, below) = placement::room_around(
        Rect::new(position.x, top, size.width, height),
        Rect::new(
            area.position.x,
            area.position.y,
            area.size.width,
            area.size.height,
        ),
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

    #[test]
    fn the_lift_is_kept() {
        let lift = BubbleLift::default();
        assert_eq!(lift.get(), 0);
        lift.set(320);
        assert_eq!(lift.get(), 320);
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
