//! Menu of the tray icon, kept in step with the interface language, the
//! translation switch and the pause while the application runs.

use std::sync::{Mutex, PoisonError};

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Manager, Result, Wry};

use crate::shell::Shell;
use crate::tray_texts::{TrayState, TrayTexts};

/// Identifier of the tray icon.
pub const TRAY: &str = "main";

/// Identifiers of the menu items.
pub const OPEN: &str = "open";
pub const TOGGLE: &str = "toggle";
pub const PAUSE: &str = "pause";
pub const SETTINGS: &str = "settings";
pub const QUIT: &str = "quit";

/// The items whose text changes, and the state they show.
pub(crate) struct TrayMenu {
    open: MenuItem<Wry>,
    toggle: MenuItem<Wry>,
    /// Pause or resume; greyed while translation is off.
    pause: MenuItem<Wry>,
    settings: MenuItem<Wry>,
    quit: MenuItem<Wry>,
    shown: Mutex<TrayState>,
}

impl TrayMenu {
    /// Items showing `state`, and the menu holding them.
    pub(crate) fn new(app: &AppHandle, state: TrayState) -> Result<(Self, Menu<Wry>)> {
        let texts = TrayTexts::of(&state);
        let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
        let items = Self {
            open: item(OPEN, &texts.open)?,
            toggle: item(TOGGLE, &texts.toggle)?,
            pause: MenuItem::with_id(app, PAUSE, &texts.pause, state.translating, None::<&str>)?,
            settings: item(SETTINGS, &texts.settings)?,
            quit: item(QUIT, &texts.quit)?,
            shown: Mutex::new(state),
        };
        let separator = PredefinedMenuItem::separator(app)?;
        let menu = Menu::with_items(
            app,
            &[
                &items.open,
                &items.toggle,
                &items.pause,
                &items.settings,
                &separator,
                &items.quit,
            ],
        )?;
        Ok((items, menu))
    }

    /// Shows `state`; does nothing if it already does. On the main thread.
    fn show(&self, app: &AppHandle, state: TrayState) -> Result<()> {
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        if *shown == state {
            return Ok(());
        }
        let texts = TrayTexts::of(&state);
        self.open.set_text(&texts.open)?;
        self.toggle.set_text(&texts.toggle)?;
        self.pause.set_text(&texts.pause)?;
        self.pause.set_enabled(state.translating)?;
        self.settings.set_text(&texts.settings)?;
        self.quit.set_text(&texts.quit)?;
        if let Some(icon) = app.tray_by_id(TRAY) {
            icon.set_tooltip(Some(&texts.tooltip))?;
        }
        *shown = state;
        Ok(())
    }
}

/// What the tray shows now, from the engine.
pub fn state(shell: &Shell) -> TrayState {
    let snapshot = shell.engine().snapshot();
    TrayState {
        language: snapshot
            .settings
            .ui_language
            .as_ref()
            .map(|code| code.as_str().to_owned()),
        translating: snapshot.translation_enabled,
        paused: snapshot.translation_paused,
    }
}

/// Puts the menu and the tooltip in the language of the interface, and makes
/// the menu say what it does now: start or stop, pause or resume. Only posts to the main
/// thread, where menus live, so the caller never waits for it.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        let (Some(menu), Some(shell)) =
            (handle.try_state::<TrayMenu>(), handle.try_state::<Shell>())
        else {
            return;
        };
        if menu.show(&handle, state(&shell)).is_err() {
            log::warn!("tray menu not updated");
        }
    });
    if posted.is_err() {
        log::debug!("tray menu not updated: the application is closing");
    }
}
