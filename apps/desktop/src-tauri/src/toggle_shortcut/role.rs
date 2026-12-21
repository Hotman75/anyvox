//! What a global shortcut does: switch translation on or off, or pause and
//! resume it. Each has its own setting; the two must differ.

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
}

impl ShortcutRole {
    /// The other shortcut, which must not use the same keys.
    pub fn other(self) -> Self {
        match self {
            Self::Toggle => Self::Pause,
            Self::Pause => Self::Toggle,
        }
    }

    /// The shortcut `settings` hold for this role.
    pub fn saved(self, settings: &Settings) -> Option<&Shortcut> {
        match self {
            Self::Toggle => settings.toggle_shortcut.as_ref(),
            Self::Pause => settings.pause_shortcut.as_ref(),
        }
    }

    /// The command that saves `shortcut` for this role.
    pub fn command(self, shortcut: Option<Shortcut>) -> EngineCommand {
        match self {
            Self::Toggle => EngineCommand::SetToggleShortcut(shortcut),
            Self::Pause => EngineCommand::SetPauseShortcut(shortcut),
        }
    }

    /// Name in the log.
    pub fn name(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Pause => "pause",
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
        assert_eq!(ShortcutRole::Toggle.other(), ShortcutRole::Pause);
        assert!(matches!(
            ShortcutRole::Pause.command(None),
            EngineCommand::SetPauseShortcut(None)
        ));
        assert!(matches!(
            ShortcutRole::Toggle.command(None),
            EngineCommand::SetToggleShortcut(None)
        ));
    }
}
