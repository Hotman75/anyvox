//! Floating typed translation: a small frameless window where the user types
//! a word or a sentence and reads its translation. It is independent of the
//! main window, of the bubble and of any voice translation: opened and closed
//! by its global shortcut or by the bubble's button.
//!
//! Pinned, it stays above the other windows, as the bubble does. It opens
//! where the user last put it, even at the next launch (see
//! [`crate::window_places`]); until then under the bubble, or in the middle
//! of the screen without it. What is typed stays in its page and goes with it.

use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

use crate::bubble_window::BUBBLE;
use crate::exiting::Exiting;
use crate::placement::{self, Rect};
use crate::reveal::{self, Reveal};
use crate::shell::Shell;
use crate::window::MAIN;
use crate::{screens, topmost, webview_process, webview_recovery, window, window_places};

/// Label of the typed translation window.
pub const TYPED: &str = "typed";

/// Tells the bubble whether the window is open (a boolean).
pub const TYPED_OPEN_CHANNEL: &str = "typed:open";

/// Size, in logical pixels: the card and the margin left for its shadow.
const WIDTH: f64 = 540.0;
const HEIGHT: f64 = 196.0;

/// How much the window covers the bubble's, in logical pixels: both leave
/// an empty margin around what they show.
const OVERLAP: f64 = 12.0;

/// Where the user last put the window, in physical pixels.
#[derive(Debug, Default)]
pub struct TypedPosition(Mutex<Memory>);

#[derive(Debug, Default)]
struct Memory {
    chosen: Option<PhysicalPosition<i32>>,
    /// Where the application itself put it: being there is no choice.
    placed: Option<PhysicalPosition<i32>>,
}

impl TypedPosition {
    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The place the user chose, if they ever moved the window.
    pub fn get(&self) -> Option<PhysicalPosition<i32>> {
        self.memory().chosen
    }

    /// Remembers the place the user chose.
    pub fn set(&self, position: PhysicalPosition<i32>) {
        self.memory().chosen = Some(position);
    }

    /// The application puts the window at `position`.
    pub fn placed(&self, position: PhysicalPosition<i32>) {
        self.memory().placed = Some(position);
    }

    /// The window is at `position`: remembered, unless it is only where the
    /// application put it.
    pub fn moved(&self, position: PhysicalPosition<i32>) {
        let mut memory = self.memory();
        if memory.placed != Some(position) {
            memory.placed = None;
            memory.chosen = Some(position);
        }
    }
}

/// What the shortcut, or the bubble's button, does with the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Open,
    Focus,
    Close,
}

impl Press {
    /// From whether the window is there and, if so, already at hand.
    fn on(focused: Option<bool>) -> Self {
        match focused {
            None => Self::Open,
            Some(false) => Self::Focus,
            Some(true) => Self::Close,
        }
    }
}

/// The shortcut was pressed: opens the window, gives it the focus if it is
/// behind, closes it if the user is typing there. Called from the shortcut's
/// own window procedure: done later, never inside it.
pub fn shortcut_pressed(app: &AppHandle) {
    on_main_thread_later(app, |app| {
        let window = app.get_webview_window(TYPED);
        let focused = window
            .as_ref()
            .map(|window| reveal::is_in_front(window) && !is_minimized(window));
        act(app, Press::on(focused));
    });
}

/// Opens the window, or closes it: the bubble's button.
pub fn toggle(app: &AppHandle) {
    on_main_thread_later(app, |app| {
        // The click itself took the focus: only a window out of sight is
        // brought back instead of closed.
        let in_sight = app
            .get_webview_window(TYPED)
            .map(|window| !is_minimized(&window));
        act(app, Press::on(in_sight));
    });
}

/// Until the consent notice is accepted, opening shows the main window,
/// where it is, instead.
fn act(app: &AppHandle, press: Press) {
    match press {
        Press::Open if !consent_accepted(app) => window::open(app),
        Press::Open => open_as(app, Reveal::Focused),
        Press::Focus => {
            if let Some(window) = app.get_webview_window(TYPED) {
                let _ = window.unminimize();
                reveal::show(&window, Reveal::Focused);
            }
        }
        Press::Close => close(app),
    }
}

fn is_minimized(window: &WebviewWindow) -> bool {
    window.is_minimized().unwrap_or(false)
}

fn consent_accepted(app: &AppHandle) -> bool {
    app.try_state::<Shell>()
        .is_some_and(|shell| shell.engine().snapshot().settings.consent_accepted)
}

/// Closes the window from its own page, once its command has answered.
pub fn close_later(app: &AppHandle) {
    on_main_thread_later(app, close);
}

/// Runs `act` on the main thread, never inside the caller: opening a window
/// there would block, and two presses in a row are taken one after the other.
fn on_main_thread_later(app: &AppHandle, act: impl FnOnce(&AppHandle) + Send + 'static) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        if app.run_on_main_thread(move || act(&handle)).is_err() {
            log::debug!("typed translation unchanged: the application is closing");
        }
    });
}

/// Whether the window is there.
pub fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window(TYPED).is_some()
}

/// Pins or releases the window as the settings now say. From any thread.
pub fn sync(app: &AppHandle) {
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(TYPED) {
            topmost::set(&window, is_pinned(&handle));
        }
    });
    if posted.is_err() {
        log::debug!("typed translation not pinned: the application is closing");
    }
}

fn is_pinned(app: &AppHandle) -> bool {
    app.try_state::<Shell>()
        .is_none_or(|shell| shell.engine().snapshot().settings.typed_pinned)
}

/// Opens the window as `reveal` says, if it is not there yet.
pub fn open_as(app: &AppHandle, reveal: Reveal) {
    let exiting = app
        .try_state::<Exiting>()
        .is_some_and(|exiting| exiting.is_marked());
    if exiting || is_open(app) {
        return;
    }
    let url = WebviewUrl::App("index.html?view=typed".into());
    let built = WebviewWindowBuilder::new(app, TYPED, url)
        .title("Anyvox")
        .inner_size(WIDTH, HEIGHT)
        .decorations(false)
        .transparent(true)
        // The page draws the card's shadow, as for the bubble.
        .shadow(false)
        .always_on_top(is_pinned(app))
        .resizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        // Placed below, once built.
        .visible(false)
        .build();
    let window = match built {
        Ok(window) => window,
        Err(error) => {
            log::error!("typed translation creation failed: {error}");
            return;
        }
    };
    log::info!("typed translation opened");
    webview_process::declare_own(&window);
    webview_recovery::watch(&window);
    place(app, &window);
    if let (Ok(position), Some(memory)) =
        (window.outer_position(), app.try_state::<TypedPosition>())
    {
        memory.placed(position);
    }
    let events = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(position) => remember(&events, *position),
        WindowEvent::Focused(false) => window_places::save(&events),
        WindowEvent::Destroyed => {
            window_places::save(&events);
            tell(&events, false);
            log::info!("typed translation closed");
        }
        _ => {}
    });
    reveal::show(&window, reveal);
    tell(app, true);
}

/// Closes the window, if open.
pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(TYPED) {
        let _ = window.destroy();
    }
}

fn tell(app: &AppHandle, open: bool) {
    if app.emit_to(BUBBLE, TYPED_OPEN_CHANNEL, open).is_err() {
        log::debug!("typed translation state not delivered");
    }
}

/// Remembers the window's place; not while minimised (Windows then puts it
/// far off the screens).
fn remember(app: &AppHandle, position: PhysicalPosition<i32>) {
    let minimised = app
        .get_webview_window(TYPED)
        .is_none_or(|window| window.is_minimized().unwrap_or(true));
    if let (false, Some(memory)) = (minimised, app.try_state::<TypedPosition>()) {
        memory.moved(position);
    }
}

/// Puts the new, still hidden `window` where the user last put it; else
/// (never moved, or left on a screen that is gone) against the bubble, or in
/// the middle of the main window's screen.
fn place(app: &AppHandle, window: &WebviewWindow) {
    let size = window.outer_size().unwrap_or_default();
    let chosen = app
        .try_state::<TypedPosition>()
        .and_then(|memory| memory.get());
    if let Some(position) = chosen {
        let monitors = app.available_monitors().unwrap_or_default();
        let screens: Vec<Rect> = monitors.iter().map(screens::bounds).collect();
        let there = Rect::new(position.x, position.y, size.width, size.height);
        if placement::touches(there, &screens) {
            screens::move_to(window, position);
            return;
        }
        log::debug!("typed translation place off screen: first place");
    }
    let bubble = app
        .get_webview_window(BUBBLE)
        .filter(|bubble| !bubble.is_minimized().unwrap_or(false));
    let beside = bubble.as_ref().and_then(rect_of);
    let monitor = bubble
        .or_else(|| app.get_webview_window(MAIN))
        .and_then(|near| near.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };
    let scale = monitor.scale_factor();
    let from = window.scale_factor().unwrap_or(scale);
    let size = placement::rescaled((size.width, size.height), from, scale);
    let area = screens::work_area(&monitor);
    #[allow(clippy::cast_possible_truncation)]
    let overlap = (OVERLAP * scale).round() as i32;
    let first = match beside {
        Some(bubble) => placement::against(size, bubble, area, overlap),
        None => placement::centered(size, area),
    };
    screens::move_to(window, PhysicalPosition::new(first.x, first.y));
}

fn rect_of(window: &WebviewWindow) -> Option<Rect> {
    let position = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
    Some(Rect::new(position.x, position.y, size.width, size.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortcut_opens_then_gives_the_focus_then_closes() {
        assert_eq!(Press::on(None), Press::Open);
        assert_eq!(Press::on(Some(false)), Press::Focus);
        assert_eq!(Press::on(Some(true)), Press::Close);
    }

    #[test]
    fn only_a_place_the_user_chose_is_remembered() {
        let memory = TypedPosition::default();
        let first = PhysicalPosition::new(700, 400);
        memory.placed(first);
        memory.moved(first);
        assert_eq!(memory.get(), None, "put there by the application");

        let chosen = PhysicalPosition::new(-40, 300);
        memory.moved(chosen);
        assert_eq!(memory.get(), Some(chosen));
        // Dragged back over the first place: a choice too.
        memory.moved(first);
        assert_eq!(memory.get(), Some(first));
    }
}
