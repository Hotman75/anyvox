//! Tells the engine whether the text can be read. Only the main window
//! shows it: minimised, hidden, closed or with a page that failed for good,
//! nobody can read, and with text alone the engine plays the voice again.

use std::sync::{Mutex, PoisonError};

use anyvox_core::api::command::EngineCommand;
use tauri::{AppHandle, Manager};

use crate::shell::Shell;
use crate::window::MAIN;

/// What the engine was last told, and whether there is a page to read.
#[derive(Debug, Default)]
pub struct TextVisibility(Mutex<State>);

#[derive(Debug, Default)]
struct State {
    page: bool,
    told: bool,
}

impl TextVisibility {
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

/// The main window has a new page.
pub fn page_opened(app: &AppHandle) {
    if let Some(visibility) = app.try_state::<TextVisibility>() {
        visibility.set_page(true);
    }
    refresh(app);
}

/// The page of the main window is gone: destroyed, or failed for good.
pub fn page_lost(app: &AppHandle) {
    if let Some(visibility) = app.try_state::<TextVisibility>() {
        visibility.set_page(false);
        tell(app, visibility.update(false));
    }
}

/// The main window may have been minimised, restored, shown or hidden.
pub fn refresh(app: &AppHandle) {
    let on_screen = app.get_webview_window(MAIN).is_some_and(|window| {
        window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false)
    });
    if let Some(visibility) = app.try_state::<TextVisibility>() {
        tell(app, visibility.update(on_screen));
    }
}

fn tell(app: &AppHandle, changed: Option<bool>) {
    let (Some(visible), Some(shell)) = (changed, app.try_state::<Shell>()) else {
        return;
    };
    log::info!("text panel on screen: {visible}");
    if shell.send(EngineCommand::SetTextVisible(visible)).is_err() {
        log::warn!("engine not told whether the text shows");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_are_told() {
        let visibility = TextVisibility::default();
        assert_eq!(visibility.update(true), None, "no page yet");
        visibility.set_page(true);
        assert_eq!(visibility.update(true), Some(true));
        assert_eq!(visibility.update(true), None);
        assert_eq!(visibility.update(false), Some(false), "minimised");
        assert_eq!(visibility.update(true), Some(true), "restored");
    }

    #[test]
    fn a_failed_page_cannot_be_read_even_on_screen() {
        let visibility = TextVisibility::default();
        visibility.set_page(true);
        assert_eq!(visibility.update(true), Some(true));
        visibility.set_page(false);
        assert_eq!(visibility.update(true), Some(false));
        assert_eq!(visibility.update(true), None);
    }
}
