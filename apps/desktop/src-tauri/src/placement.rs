//! Window geometry, in physical pixels and without any Tauri type: whether
//! a remembered place is still on a screen, where a window opened over
//! another one goes, and how much room a window has above and below it.

/// A rectangle on the virtual desktop, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// Part of a window, in each direction, that must lie on a screen for the
/// user to grab it again.
pub const MIN_VISIBLE: u32 = 48;

impl Rect {
    /// A rectangle from its top-left corner and size.
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn right(self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    fn bottom(self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }
}

/// Length shared by the segments `[a, a + a_len)` and `[b, b + b_len)`.
fn overlap(a: i32, a_len: u32, b: i32, b_len: u32) -> i64 {
    let start = i64::from(a).max(i64::from(b));
    let end = (i64::from(a) + i64::from(a_len)).min(i64::from(b) + i64::from(b_len));
    (end - start).max(0)
}

/// Whether `window` can be reached on one of `areas` (the screens' work
/// areas): enough of it shows there, its top edge (where the title bar is)
/// included.
pub fn is_reachable(window: Rect, areas: &[Rect]) -> bool {
    let min = i64::from(MIN_VISIBLE);
    areas.iter().any(|area| {
        let top = i64::from(window.y);
        overlap(window.x, window.width, area.x, area.width) >= min
            && overlap(window.y, window.height, area.y, area.height) >= min
            && top >= i64::from(area.y)
            && top + min <= area.bottom()
    })
}

/// Where a window of `size` (width, height) goes to be centred over
/// `parent`, then moved (and shrunk if larger) to stay inside `area`, the
/// work area of the parent's screen.
pub fn centered_over(size: (u32, u32), parent: Rect, area: Rect) -> Rect {
    let width = size.0.min(area.width);
    let height = size.1.min(area.height);
    let x = clamp_start(
        i64::from(parent.x) + (i64::from(parent.width) - i64::from(width)) / 2,
        width,
        area.x,
        area.right(),
    );
    let y = clamp_start(
        i64::from(parent.y) + (i64::from(parent.height) - i64::from(height)) / 2,
        height,
        area.y,
        area.bottom(),
    );
    Rect::new(x, y, width, height)
}

/// `window` moved, as little as possible, to lie entirely inside `area`;
/// against its left or top edge where it is larger than the area.
pub fn kept_inside(window: Rect, area: Rect) -> Rect {
    Rect {
        x: clamp_start(i64::from(window.x), window.width, area.x, area.right()),
        y: clamp_start(i64::from(window.y), window.height, area.y, area.bottom()),
        ..window
    }
}

/// Room left in `area` above and below `window`, in that order (zero on a
/// side where the window already overflows the area).
pub fn room_around(window: Rect, area: Rect) -> (u32, u32) {
    let above = i64::from(window.y) - i64::from(area.y);
    let below = area.bottom() - window.bottom();
    let clamp = |room: i64| u32::try_from(room.max(0)).unwrap_or(u32::MAX);
    (clamp(above), clamp(below))
}

/// `start` moved so `[start, start + len)` fits in `[min, max)`, or starts
/// at `min` when `len` is larger than the room there.
fn clamp_start(start: i64, len: u32, min: i32, max: i64) -> i32 {
    let highest = (max - i64::from(len)).max(i64::from(min));
    let clamped = start.clamp(i64::from(min), highest);
    // Between two `i32` bounds (`max - len` is at least `min`).
    i32::try_from(clamped).unwrap_or(min)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0, 0, 1920, 1040);
    const LEFT_SCREEN: Rect = Rect::new(-1280, 200, 1280, 984);

    #[test]
    fn a_window_on_a_screen_is_reachable() {
        let window = Rect::new(100, 100, 360, 600);
        assert!(is_reachable(window, &[SCREEN]));
        assert!(is_reachable(
            Rect::new(-900, 300, 360, 600),
            &[SCREEN, LEFT_SCREEN]
        ));
    }

    #[test]
    fn a_window_off_every_screen_is_not() {
        // The screen it was on is unplugged.
        assert!(!is_reachable(Rect::new(-900, 300, 360, 600), &[SCREEN]));
        // Almost entirely off the right edge.
        assert!(!is_reachable(Rect::new(1900, 100, 360, 600), &[SCREEN]));
        // Title bar above the top of the screen.
        assert!(!is_reachable(Rect::new(100, -50, 360, 600), &[SCREEN]));
        // Title bar below the work area (over the taskbar).
        assert!(!is_reachable(Rect::new(100, 1020, 360, 600), &[SCREEN]));
        assert!(!is_reachable(Rect::new(100, 100, 360, 600), &[]));
    }

    #[test]
    fn centres_over_the_parent() {
        let parent = Rect::new(800, 200, 360, 600);
        assert_eq!(
            centered_over((780, 680), parent, SCREEN),
            Rect::new(590, 160, 780, 680)
        );
    }

    #[test]
    fn stays_inside_the_work_area() {
        // Parent against the top-left corner: pushed right and down.
        let corner = Rect::new(0, 0, 360, 600);
        assert_eq!(
            centered_over((780, 680), corner, SCREEN),
            Rect::new(0, 0, 780, 680)
        );
        // Parent against the bottom-right corner: pushed left and up.
        let far = Rect::new(1700, 900, 360, 600);
        assert_eq!(
            centered_over((780, 680), far, SCREEN),
            Rect::new(1140, 360, 780, 680)
        );
        // On a screen left of the primary one, at negative coordinates.
        let left = Rect::new(-1300, 250, 360, 600);
        assert_eq!(
            centered_over((780, 680), left, LEFT_SCREEN),
            Rect::new(-1280, 210, 780, 680)
        );
    }

    #[test]
    fn a_window_larger_than_the_work_area_is_shrunk_to_it() {
        let small = Rect::new(0, 0, 1024, 600);
        let parent = Rect::new(300, 0, 360, 600);
        assert_eq!(
            centered_over((1200, 680), parent, small),
            Rect::new(0, 0, 1024, 600)
        );
    }

    #[test]
    fn a_window_grown_past_an_edge_comes_back_inside() {
        // Widened past the right edge.
        assert_eq!(
            kept_inside(Rect::new(1600, 300, 420, 64), SCREEN),
            Rect::new(1500, 300, 420, 64)
        );
        // Grown past the bottom, over the taskbar.
        assert_eq!(
            kept_inside(Rect::new(100, 900, 420, 400), SCREEN),
            Rect::new(100, 640, 420, 400)
        );
        // Past the left and top edges of a screen at negative coordinates.
        assert_eq!(
            kept_inside(Rect::new(-1400, 150, 420, 64), LEFT_SCREEN),
            Rect::new(-1280, 200, 420, 64)
        );
    }

    #[test]
    fn a_window_already_inside_stays_put() {
        let window = Rect::new(1500, 976, 420, 64);
        assert_eq!(kept_inside(window, SCREEN), window);
    }

    #[test]
    fn a_window_larger_than_the_screen_shows_its_top_left_corner() {
        assert_eq!(
            kept_inside(Rect::new(500, 500, 3000, 2000), SCREEN),
            Rect::new(0, 0, 3000, 2000)
        );
    }

    #[test]
    fn room_around_a_bubble() {
        // Near the bottom of the work area: more room above.
        let bubble = Rect::new(100, 900, 420, 64);
        assert_eq!(room_around(bubble, SCREEN), (900, 76));
        // On a screen at negative coordinates.
        let left = Rect::new(-1000, 250, 420, 64);
        assert_eq!(room_around(left, LEFT_SCREEN), (50, 870));
        // Partly off the area: no room on that side.
        let off = Rect::new(100, 1000, 420, 64);
        assert_eq!(room_around(off, SCREEN), (1000, 0));
    }

    #[test]
    fn centres_over_a_small_bubble() {
        let bubble = Rect::new(1000, 50, 420, 64);
        assert_eq!(
            centered_over((780, 680), bubble, SCREEN),
            Rect::new(820, 0, 780, 680)
        );
    }
}
