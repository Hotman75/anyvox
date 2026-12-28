//! What a global shortcut does: switch translation on or off, pause and
//! resume it, or open and close the floating typed translation. Each has its
//! own setting; all must differ.

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::settings::Settings;
use anyvox_core::config::shortcut::Shortcut;

/// The action of a global shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutRole {
    /// Switches translation on or off.
    Toggle,
    /// Pauses translation, or resumes it.
    Pause,
    /// Opens the floating typed translation, or closes it.
    Typed,
}

impl ShortcutRole {
    /// Every shortcut, the first ones keeping their keys when a settings
    /// file gives the same ones to several.
    pub const ALL: [Self; 3] = [Self::Toggle, Self::Pause, Self::Typed];

    /// The other shortcuts, which must not use the same keys.
    pub fn others(self) -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(move |role| *role != self)
    }

    /// The shortcuts that keep their keys against this one.
    pub fn before(self) -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().take_while(move |role| *role != self)
    }

    /// The shortcut `settings` hold for this role.
    pub fn saved(self, settings: &Settings) -> Option<&Shortcut> {
        match self {
            Self::Toggle => settings.toggle_shortcut.as_ref(),
            Self::Pause => settings.pause_shortcut.as_ref(),
            Self::Typed => settings.typed_shortcut.as_ref(),
        }
    }

    /// The command that saves `shortcut` for this role.
    pub fn command(self, shortcut: Option<Shortcut>) -> EngineCommand {
        match self {
            Self::Toggle => EngineCommand::SetToggleShortcut(shortcut),
            Self::Pause => EngineCommand::SetPauseShortcut(shortcut),
            Self::Typed => EngineCommand::SetTypedShortcut(shortcut),
        }
    }

    /// Name in the log.
    pub fn name(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Pause => "pause",
            Self::Typed => "typed text",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_role_reads_and_saves_its_own_setting() {
        let settings = Settings {
            toggle_shortcut: Shortcut::new("Ctrl+Alt+T"),
            pause_shortcut: Shortcut::new("Ctrl+Alt+P"),
            typed_shortcut: Shortcut::new("Ctrl+Alt+K"),
            ..Settings::default()
        };
        assert_eq!(
            ShortcutRole::Toggle.saved(&settings).map(Shortcut::as_str),
            Some("Ctrl+Alt+T")
        );
        assert_eq!(
            ShortcutRole::Pause.saved(&settings).map(Shortcut::as_str),
            Some("Ctrl+Alt+P")
        );
        assert_eq!(
            ShortcutRole::Typed.saved(&settings).map(Shortcut::as_str),
            Some("Ctrl+Alt+K")
        );
        assert!(matches!(
            ShortcutRole::Typed.command(None),
            EngineCommand::SetTypedShortcut(None)
        ));
        assert!(matches!(
            ShortcutRole::Pause.command(None),
            EngineCommand::SetPauseShortcut(None)
        ));
        assert!(matches!(
            ShortcutRole::Toggle.command(None),
            EngineCommand::SetToggleShortcut(None)
        ));
    }

    #[test]
    fn each_role_gives_way_to_those_before_it() {
        use ShortcutRole::{Pause, Toggle, Typed};
        assert_eq!(Pause.others().collect::<Vec<_>>(), [Toggle, Typed]);
        assert_eq!(Toggle.before().count(), 0);
        assert_eq!(Pause.before().collect::<Vec<_>>(), [Toggle]);
        assert_eq!(Typed.before().collect::<Vec<_>>(), [Toggle, Pause]);
    }
}
