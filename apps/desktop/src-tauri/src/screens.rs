//! The screens as [`Rect`]s, the link between Tauri's monitors and the
//! geometry of [`crate::placement`], and moving a window from one to another.

use tauri::{Monitor, PhysicalPosition, Runtime, WebviewWindow};

use crate::placement::Rect;

/// The whole of `monitor`, taskbar included.
pub fn bounds(monitor: &Monitor) -> Rect {
    let (position, size) = (monitor.position(), monitor.size());
    Rect::new(position.x, position.y, size.width, size.height)
}

/// Moves `window` to `position`, again if it was shifted: reaching a screen
/// of another scale may do it, and a place kept shifted would drift a little
/// more each time.
pub fn move_to<R: Runtime>(window: &WebviewWindow<R>, position: PhysicalPosition<i32>) {
    let _ = window.set_position(position);
    if window.outer_position().is_ok_and(|at| at != position) {
        let _ = window.set_position(position);
    }
}

/// Work area of `monitor` (its screen without the taskbar).
pub fn work_area(monitor: &Monitor) -> Rect {
    let area = monitor.work_area();
    Rect::new(
        area.position.x,
        area.position.y,
        area.size.width,
        area.size.height,
    )
}
