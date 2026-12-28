//! Keeps the registered shortcut in step with the settings.

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyvox_core::config::settings::Settings;
use tauri_plugin_global_shortcut::Shortcut as Keys;

use crate::dto::input;
use crate::error::ShellError;
use crate::shell::Shell;
use crate::toggle_shortcut::keys;
use crate::toggle_shortcut::role::ShortcutRole;

/// Takes key combinations for this application, or gives them back.
pub trait KeyRegistrar: fmt::Debug + Send + Sync {
    /// Takes `keys`; [`ShellError::ShortcutTaken`] when another application
    /// holds them, [`ShellError::ShortcutUnavailable`] on any other refusal.
    fn register(&self, keys: Keys) -> Result<(), ShellError>;

    /// Gives `keys` back.
    fn unregister(&self, keys: Keys);
}

#[derive(Debug, Default)]
struct State {
    /// What the settings ask for, if it can be read.
    wanted: Option<Keys>,
    /// What is registered now.
    registered: Option<Keys>,
    /// Why the wanted shortcut does not work.
    problem: Option<ShellError>,
}

/// The shortcut of the settings, registered. One per [`ShortcutRole`]: the
/// one that switches translation (this type, managed by Tauri), the one that
/// pauses it ([`PauseShortcut`](crate::toggle_shortcut::PauseShortcut)) and
/// the one of the floating typed translation
/// ([`TypedShortcut`](crate::toggle_shortcut::TypedShortcut)).
///
/// The registrar waits for the main thread while the state is locked: once
/// the application runs, call this from other threads only.
#[derive(Debug)]
pub struct ToggleShortcut {
    role: ShortcutRole,
    registrar: Box<dyn KeyRegistrar>,
    state: Mutex<State>,
}

impl ToggleShortcut {
    /// The shortcut that switches translation; nothing registered yet.
    pub fn new(registrar: Box<dyn KeyRegistrar>) -> Self {
        Self::with_role(ShortcutRole::Toggle, registrar)
    }

    /// The shortcut of `role`; nothing registered yet.
    pub fn with_role(role: ShortcutRole, registrar: Box<dyn KeyRegistrar>) -> Self {
        Self {
            role,
            registrar,
            state: Mutex::default(),
        }
    }

    /// What this shortcut does.
    pub fn role(&self) -> ShortcutRole {
        self.role
    }

    /// Registers the shortcut of the settings at start-up. A refusal does
    /// not stop the application: it is kept as the [`problem`](Self::problem).
    pub fn start(&self, shell: &Shell) {
        let settings = shell.engine().snapshot().settings;
        let Some(saved) = self.role.saved(&settings) else {
            return;
        };
        let mut state = self.lock();
        match keys::parse(saved.as_str()) {
            // Several saved with the same keys: the first role keeps them,
            // the others are left unregistered, even after a suspension.
            Ok(keys) if used_by(self.role.before(), &settings, keys) => {
                state.problem = Some(ShellError::ShortcutDuplicate);
            }
            Ok(keys) => {
                state.wanted = Some(keys);
                self.register_wanted(&mut state);
            }
            Err(error) => state.problem = Some(error),
        }
        if let Some(problem) = state.problem {
            log::warn!(
                "global {} shortcut not active: {}",
                self.role.name(),
                problem.code()
            );
        }
    }

    /// Changes the shortcut and saves it; `None`: no shortcut. When the new
    /// one is refused, the previous one stays registered and saved.
    pub fn set(&self, shell: &Shell, shortcut: Option<&str>) -> Result<(), ShellError> {
        let saved = shortcut
            .map(|text| input::shortcut(text).map_err(|_| ShellError::ShortcutInvalid))
            .transpose()?;
        let wanted = saved
            .as_ref()
            .map(|text| keys::parse(text.as_str()))
            .transpose()?;
        if let Some(keys) = wanted
            && used_by(
                self.role.others(),
                &shell.engine().snapshot().settings,
                keys,
            )
        {
            return Err(ShellError::ShortcutDuplicate);
        }

        let mut state = self.lock();
        let previous = state.registered;
        let added = wanted.filter(|keys| previous != Some(*keys));
        if let Some(keys) = added {
            self.registrar.register(keys)?;
        }
        if let Err(error) = shell.send(self.role.command(saved)) {
            if let Some(keys) = added {
                self.registrar.unregister(keys);
            }
            return Err(error);
        }
        if let Some(keys) = previous.filter(|keys| wanted != Some(*keys)) {
            self.registrar.unregister(keys);
        }
        *state = State {
            wanted,
            registered: wanted,
            problem: None,
        };
        Ok(())
    }

    /// Registers the saved shortcut if it was left aside only because
    /// another one had the same keys, and no longer has.
    pub fn retry_duplicate(&self, shell: &Shell) {
        {
            let mut state = self.lock();
            if state.problem != Some(ShellError::ShortcutDuplicate) {
                return;
            }
            state.problem = None;
        }
        self.start(shell);
    }

    /// Why the saved shortcut does not work, if it does not.
    pub fn problem(&self) -> Option<ShellError> {
        self.lock().problem
    }

    /// Releases the shortcut while the user presses a new one: Windows
    /// keeps a registered combination from the windows, and pressing it
    /// would switch translation.
    pub fn suspend(&self) {
        let mut state = self.lock();
        if let Some(keys) = state.registered.take() {
            self.registrar.unregister(keys);
        }
    }

    /// Registers the shortcut again after [`suspend`](Self::suspend); does
    /// nothing if it already is.
    pub fn resume(&self) {
        self.register_wanted(&mut self.lock());
    }

    fn register_wanted(&self, state: &mut State) {
        let Some(keys) = state.wanted else { return };
        if state.registered.is_some() {
            return;
        }
        match self.registrar.register(keys) {
            Ok(()) => {
                state.registered = Some(keys);
                state.problem = None;
            }
            Err(error) => state.problem = Some(error),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whether one of `roles` has `keys` in `settings`: Windows gives a
/// combination to one action only.
fn used_by(mut roles: impl Iterator<Item = ShortcutRole>, settings: &Settings, keys: Keys) -> bool {
    roles.any(|role| {
        role.saved(settings)
            .and_then(|saved| keys::parse(saved.as_str()).ok())
            == Some(keys)
    })
}
