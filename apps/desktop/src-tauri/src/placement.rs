//! Window geometry, in physical pixels and without any Tauri type: whether
//! a remembered place is still on a screen, where a window goes the first
//! time, how it is kept inside a screen, and how much room it has above and
//! below it.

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

/// Index of the one of `areas` that shows most of `window`, among those
/// where it can be reached.
pub fn main_area(window: Rect, areas: &[Rect]) -> Option<usize> {
    let shown = |area: &Rect| {
        overlap(window.x, window.width, area.x, area.width).saturating_mul(overlap(
            window.y,
            window.height,
            area.y,
            area.height,
        ))
    };
    areas
        .iter()
        .enumerate()
        .filter(|(_, area)| is_reachable(window, &[**area]))
        .max_by_key(|(_, area)| shown(area))
        .map(|(index, _)| index)
}

/// Whether any part of `window` lies on one of `areas`.
pub fn touches(window: Rect, areas: &[Rect]) -> bool {
    areas.iter().any(|area| {
        overlap(window.x, window.width, area.x, area.width) > 0
            && overlap(window.y, window.height, area.y, area.height) > 0
    })
}

/// A window of `size` in the middle of `area`.
pub fn centered(size: (u32, u32), area: Rect) -> Rect {
    let x = middle(area.x, area.width, size.0);
    let y = middle(area.y, area.height, size.1);
    kept_inside(Rect::new(x, y, size.0, size.1), area)
}

/// A window of `size` in the middle of `area`'s width, `gap` under its top
/// edge (above it when negative).
pub fn top_centered(size: (u32, u32), area: Rect, gap: i32) -> Rect {
    Rect::new(
        middle(area.x, area.width, size.0),
        area.y.saturating_add(gap),
        size.0,
        size.1,
    )
}

/// A window of `size` in the middle of `area`'s width, `gap` above its
/// bottom edge.
pub fn bottom_centered(size: (u32, u32), area: Rect, gap: i32) -> Rect {
    let top = area.bottom() - i64::from(size.1) - i64::from(gap);
    Rect::new(
        middle(area.x, area.width, size.0),
        i32::try_from(top).unwrap_or(area.y),
        size.0,
        size.1,
    )
}

/// A window of `size` under `anchor`, centred on it and covering `overlap` of
/// it; above it when there is no room below but there is above. Kept inside
/// `area`.
pub fn against(size: (u32, u32), anchor: Rect, area: Rect, overlap: i32) -> Rect {
    let (above, below) = room_around(anchor, area);
    let needed = i64::from(size.1) - i64::from(overlap);
    let fits = |room: u32| i64::from(room) >= needed;
    let top = if fits(below) || !fits(above) {
        anchor.bottom() - i64::from(overlap)
    } else {
        i64::from(anchor.y) - needed
    };
    let x = middle(anchor.x, anchor.width, size.0);
    let y = i32::try_from(top).unwrap_or(area.y);
    kept_inside(Rect::new(x, y, size.0, size.1), area)
}

/// Start of a segment of `len` centred in `[start, start + room)`.
fn middle(start: i32, room: u32, len: u32) -> i32 {
    let centred = i64::from(start) + (i64::from(room) - i64::from(len)) / 2;
    i32::try_from(centred).unwrap_or(start)
}

/// A size read at the display scale `from`, at the scale `to`; unchanged if
/// either is unusable.
pub fn rescaled((width, height): (u32, u32), from: f64, to: f64) -> (u32, u32) {
    let ratio = to / from;
    if !ratio.is_finite() || ratio <= 0.0 {
        return (width, height);
    }
    // Saturates at the bounds of `u32`.
    let side = |length: u32| (f64::from(length) * ratio).round() as u32;
    (side(width), side(height))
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
    fn a_window_across_two_screens_belongs_to_the_one_showing_most_of_it() {
        let mostly_left = Rect::new(-300, 300, 360, 600);
        assert_eq!(main_area(mostly_left, &[SCREEN, LEFT_SCREEN]), Some(1));
        assert_eq!(main_area(mostly_left, &[LEFT_SCREEN, SCREEN]), Some(0));
        // Its own screen is unplugged: the other one still shows enough.
        assert_eq!(main_area(mostly_left, &[SCREEN]), Some(0));
        assert_eq!(main_area(Rect::new(-900, 300, 360, 600), &[SCREEN]), None);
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
    fn the_first_place_is_the_middle_of_the_screen() {
        assert_eq!(centered((360, 640), SCREEN), Rect::new(780, 200, 360, 640));
        assert_eq!(
            centered((360, 640), LEFT_SCREEN),
            Rect::new(-820, 372, 360, 640)
        );
        // Taller than the screen: its title bar still shows.
        assert_eq!(centered((360, 1200), SCREEN), Rect::new(780, 0, 360, 1200));
    }

    #[test]
    fn the_bubble_starts_at_the_top_in_the_middle() {
        assert_eq!(
            top_centered((420, 64), SCREEN, -2),
            Rect::new(750, -2, 420, 64)
        );
        assert_eq!(
            top_centered((420, 64), LEFT_SCREEN, 8),
            Rect::new(-850, 208, 420, 64)
        );
    }

    #[test]
    fn the_subtitles_start_at_the_bottom_in_the_middle() {
        let area = Rect::new(-1000, 200, 1000, 600);
        assert_eq!(
            bottom_centered((760, 112), area, 24),
            Rect::new(-880, 664, 760, 112)
        );
    }

    #[test]
    fn a_window_goes_against_the_bubble() {
        let bubble = Rect::new(700, 10, 420, 64);
        assert_eq!(
            against((540, 196), bubble, SCREEN, 12),
            Rect::new(640, 62, 540, 196)
        );
        // No room below: above it.
        let low = Rect::new(700, 900, 420, 64);
        assert_eq!(
            against((540, 196), low, SCREEN, 12),
            Rect::new(640, 716, 540, 196)
        );
        // In a corner: moved inside the screen.
        let corner = Rect::new(1700, 10, 220, 64);
        assert_eq!(
            against((540, 196), corner, SCREEN, 12),
            Rect::new(1380, 62, 540, 196)
        );
    }

    #[test]
    fn a_window_partly_on_a_screen_touches_it() {
        assert!(touches(Rect::new(1900, 1000, 420, 64), &[SCREEN]));
        assert!(!touches(Rect::new(1920, 1000, 420, 64), &[SCREEN]));
        assert!(!touches(Rect::new(0, 0, 420, 64), &[]));
    }

    #[test]
    fn a_size_follows_the_display_scale() {
        assert_eq!(rescaled((360, 640), 1.0, 1.5), (540, 960));
        assert_eq!(rescaled((540, 960), 1.5, 1.0), (360, 640));
        assert_eq!(rescaled((360, 640), 0.0, 1.5), (360, 640));
        assert_eq!(rescaled((360, 640), f64::NAN, 1.5), (360, 640));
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
}
