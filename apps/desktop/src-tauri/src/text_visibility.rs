//! Tells the engine whether the text can be read, in each window that shows
//! it: the main window (its text panel) and the subtitles. Minimised,
//! hidden, closed or with a page that failed for good, nobody can read a
//! window; with text alone and none to read, the engine plays the voice
//! again.

use std::sync::{Mutex, PoisonError};

use anyvox_core::api::command::EngineCommand;
use tauri::{AppHandle, Manager};

use crate::shell::Shell;
use crate::subtitles_window::SUBTITLES;
use crate::window::MAIN;

/// What the engine was last told of each window that shows text.
#[derive(Debug, Default)]
pub struct TextVisibility {
    main: Readable,
    subtitles: Readable,
}

impl TextVisibility {
    /// The window labelled `label`, if it shows text.
    fn of(&self, label: &str) -> Option<&Readable> {
        match label {
            MAIN => Some(&self.main),
            SUBTITLES => Some(&self.subtitles),
            _ => None,
        }
    }
}

/// Whether a window can be read.
#[derive(Debug, Default)]
struct Readable(Mutex<State>);

/// Whether there is a page to read, and what the engine was last told.
#[derive(Debug, Default)]
struct State {
    page: bool,
    told: bool,
}

impl Readable {
    /// The answer to give the engine for a window now `on_screen`, if it
    /// changed.
    fn update(&self, on_screen: bool) -> Option<bool> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let readable = state.page && on_screen;
        (std::mem::replace(&mut state.told, readable) != readable).then_some(readable)
    }

    fn set_page(&self, page: bool) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).page = page;
    }
}

/// The window labelled `label` has a new page.
pub fn page_opened(app: &AppHandle, label: &str) {
    if let Some(visibility) = app.try_state::<TextVisibility>()
        && let Some(window) = visibility.of(label)
    {
        window.set_page(true);
    }
    refresh(app, label);
}

/// The page of the window labelled `label` is gone: destroyed, or failed
/// for good.
pub fn page_lost(app: &AppHandle, label: &str) {
    if let Some(visibility) = app.try_state::<TextVisibility>()
        && let Some(window) = visibility.of(label)
    {
        window.set_page(false);
        tell(app, label, window.update(false));
    }
}

/// The window labelled `label` may have been minimised, restored, shown or
/// hidden.
pub fn refresh(app: &AppHandle, label: &str) {
    let on_screen = app.get_webview_window(label).is_some_and(|window| {
        window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false)
    });
    if let Some(visibility) = app.try_state::<TextVisibility>()
        && let Some(window) = visibility.of(label)
    {
        tell(app, label, window.update(on_screen));
    }
}

fn tell(app: &AppHandle, label: &str, changed: Option<bool>) {
    let (Some(visible), Some(shell)) = (changed, app.try_state::<Shell>()) else {
        return;
    };
    log::info!("text on screen in {label}: {visible}");
    let command = if label == SUBTITLES {
        EngineCommand::SetSubtitlesVisible(visible)
    } else {
        EngineCommand::SetTextVisible(visible)
    };
    if shell.send(command).is_err() {
        log::warn!("engine not told whether the text shows");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_are_told() {
        let window = Readable::default();
        assert_eq!(window.update(true), None, "no page yet");
        window.set_page(true);
        assert_eq!(window.update(true), Some(true));
        assert_eq!(window.update(true), None);
        assert_eq!(window.update(false), Some(false), "minimised");
        assert_eq!(window.update(true), Some(true), "restored");
    }

    #[test]
    fn a_failed_page_cannot_be_read_even_on_screen() {
        let window = Readable::default();
        window.set_page(true);
        assert_eq!(window.update(true), Some(true));
        window.set_page(false);
        assert_eq!(window.update(true), Some(false));
        assert_eq!(window.update(true), None);
    }

    #[test]
    fn each_window_is_told_apart_and_the_bubble_shows_no_text() {
        let visibility = TextVisibility::default();
        let main = visibility.of(MAIN).unwrap();
        main.set_page(true);
        assert_eq!(main.update(true), Some(true));
        assert_eq!(visibility.of(SUBTITLES).unwrap().update(true), None);
        assert!(visibility.of(crate::bubble_window::BUBBLE).is_none());
    }
}
