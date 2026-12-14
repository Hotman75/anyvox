//! Where a new settings window goes: centred over the main window if it is
//! there, else over the bubble, and kept inside the work area of that
//! window's screen.

use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow,
};

use crate::bubble_window::BUBBLE;
use crate::placement::{self, Rect};
use crate::window::MAIN;

/// Places the new, still hidden `window` of `logical_size` (width, height,
/// in logical pixels) over the application's window; with neither main
/// window nor bubble on screen, it keeps the default place.
pub fn place_over_app<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    logical_size: (f64, f64),
) {
    let Some(parent) = [MAIN, BUBBLE]
        .into_iter()
        .filter_map(|label| app.get_webview_window(label))
        .find(|parent| {
            parent.is_visible().unwrap_or(false) && !parent.is_minimized().unwrap_or(true)
        })
    else {
        return;
    };
    let (Ok(position), Ok(size), Ok(Some(monitor))) = (
        parent.outer_position(),
        parent.outer_size(),
        parent.current_monitor(),
    ) else {
        return;
    };
    let wanted: PhysicalSize<u32> =
        LogicalSize::new(logical_size.0, logical_size.1).to_physical(monitor.scale_factor());
    let area = monitor.work_area();
    let place = placement::centered_over(
        (wanted.width, wanted.height),
        Rect::new(position.x, position.y, size.width, size.height),
        Rect::new(
            area.position.x,
            area.position.y,
            area.size.width,
            area.size.height,
        ),
    );
    // Moved first: reaching a screen of another scale resizes the window,
    // the size set next wins.
    let _ = window.set_position(PhysicalPosition::new(place.x, place.y));
    let _ = window.set_size(PhysicalSize::new(place.width, place.height));
}
