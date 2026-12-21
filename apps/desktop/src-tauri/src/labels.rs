//! Texts the shell shows itself (tray menu, spending notification, start-up
//! failure), read from the interface's translation files so every text lives
//! in one place.

use serde_json::Value;

use crate::dto::usage::SpendingPeriodDto;

/// Interface translation files, by primary language subtag.
const LOCALES: &[(&str, &str)] = &[
    ("en", include_str!("../../src/i18n/locales/en.json")),
    ("fr", include_str!("../../src/i18n/locales/fr.json")),
];

/// Language used when the preferred one has no translation file.
const FALLBACK: &str = "en";

/// Labels of the tray icon and its menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayLabels {
    /// Tooltip of the icon.
    pub tooltip: String,
    /// "Open" menu item.
    pub open: String,
    /// Menu item while translation is off.
    pub start: String,
    /// Same item while translation is on.
    pub stop: String,
    /// Item that pauses translation.
    pub pause: String,
    /// Same item while translation is paused.
    pub resume: String,
    /// "Settings" menu item.
    pub settings: String,
    /// "Quit" menu item.
    pub quit: String,
    /// Question asked before quitting while a recording waits unsaved.
    pub quit_pending: String,
    /// Same question while the recording is still running.
    pub quit_recording: String,
    /// Same question while the recording is being written to a file.
    pub quit_saving: String,
    /// Button that quits all the same.
    pub quit_anyway: String,
    /// Button that keeps the application (and the recording).
    pub quit_keep: String,
    /// Same question while the virtual cable is being installed.
    pub quit_cable: String,
    /// Button that quits during that installation.
    pub quit_cable_anyway: String,
    /// Button that lets that installation go on.
    pub quit_cable_keep: String,
}

/// Tray labels in `ui_language` if set, else in the Windows display language.
pub fn tray_labels(ui_language: Option<&str>) -> TrayLabels {
    let system = sys_locale::get_locale();
    let locale = pick_locale(ui_language.or(system.as_deref()));
    TrayLabels {
        tooltip: text(locale, "tray", "tooltip"),
        open: text(locale, "tray", "open"),
        start: text(locale, "tray", "start"),
        stop: text(locale, "tray", "stop"),
        pause: text(locale, "tray", "pause"),
        resume: text(locale, "tray", "resume"),
        settings: text(locale, "tray", "settings"),
        quit: text(locale, "tray", "quit"),
        quit_pending: text(locale, "tray", "quitPending"),
        quit_recording: text(locale, "tray", "quitRecording"),
        quit_saving: text(locale, "tray", "quitSaving"),
        quit_anyway: text(locale, "tray", "quitAnyway"),
        quit_keep: text(locale, "tray", "quitKeep"),
        quit_cable: text(locale, "tray", "quitCable"),
        quit_cable_anyway: text(locale, "tray", "quitCableAnyway"),
        quit_cable_keep: text(locale, "tray", "quitCableKeep"),
    }
}

/// Texts of a spending notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpendingNoticeLabels {
    /// Title.
    pub title: String,
    /// Message.
    pub body: String,
}

/// Texts telling that the threshold of `period` is reached, in
/// `ui_language` if set, else in the Windows display language; `stops`:
/// reaching the month's stops translation.
pub fn spending_notice_labels(
    ui_language: Option<&str>,
    period: SpendingPeriodDto,
    stops: bool,
) -> SpendingNoticeLabels {
    let system = sys_locale::get_locale();
    let locale = pick_locale(ui_language.or(system.as_deref()));
    let (title, body) = match period {
        SpendingPeriodDto::Day => ("dayTitle", "body"),
        SpendingPeriodDto::Month if stops => ("monthTitle", "bodyStopped"),
        SpendingPeriodDto::Month => ("monthTitle", "body"),
    };
    SpendingNoticeLabels {
        title: text(locale, "spendingNotice", title),
        body: text(locale, "spendingNotice", body),
    }
}

/// Texts of the dialog shown when Anyvox cannot start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupFailureLabels {
    /// Dialog title.
    pub title: String,
    /// Message, with the log folder filled in.
    pub message: String,
}

/// Start-up failure texts in the Windows display language (settings may not
/// be readable at that point), pointing at `log_folder`.
pub fn startup_failure_labels(log_folder: &str) -> StartupFailureLabels {
    let system = sys_locale::get_locale();
    let locale = pick_locale(system.as_deref());
    StartupFailureLabels {
        title: text(locale, "startup", "title"),
        message: text(locale, "startup", "failed").replace("{{folder}}", log_folder),
    }
}

/// The translation file for `language` (a BCP-47 tag such as `fr-FR`), or
/// the fallback.
fn pick_locale(language: Option<&str>) -> &'static str {
    let primary = language
        .and_then(|tag| tag.split(['-', '_']).next())
        .map(str::to_ascii_lowercase);
    LOCALES
        .iter()
        .map(|(code, _)| *code)
        .find(|code| primary.as_deref() == Some(*code))
        .unwrap_or(FALLBACK)
}

/// `section.key` in `locale`, else in the fallback, else the key itself.
fn text(locale: &str, section: &str, key: &str) -> String {
    lookup(locale, section, key)
        .or_else(|| lookup(FALLBACK, section, key))
        .unwrap_or_else(|| format!("{section}.{key}"))
}

fn lookup(locale: &str, section: &str, key: &str) -> Option<String> {
    let (_, file) = LOCALES.iter().find(|(code, _)| *code == locale)?;
    let root: Value = serde_json::from_str(file).ok()?;
    root.get(section)?.get(key)?.as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_primary_subtag() {
        assert_eq!(pick_locale(Some("fr-FR")), "fr");
        assert_eq!(pick_locale(Some("FR")), "fr");
        assert_eq!(pick_locale(Some("de-DE")), FALLBACK);
        assert_eq!(pick_locale(None), FALLBACK);
    }

    #[test]
    fn every_locale_has_the_tray_texts() {
        for (code, _) in LOCALES {
            for key in [
                "tooltip",
                "open",
                "start",
                "stop",
                "settings",
                "quit",
                "quitPending",
                "quitRecording",
                "quitSaving",
                "quitAnyway",
                "quitKeep",
                "quitCable",
                "quitCableAnyway",
                "quitCableKeep",
            ] {
                assert!(lookup(code, "tray", key).is_some(), "{code}: tray.{key}");
            }
        }
    }

    #[test]
    fn every_locale_has_the_spending_notices() {
        for (code, _) in LOCALES {
            for key in ["dayTitle", "monthTitle", "body", "bodyStopped"] {
                assert!(
                    lookup(code, "spendingNotice", key).is_some(),
                    "{code}: spendingNotice.{key}"
                );
            }
        }
    }

    #[test]
    fn only_the_month_tells_that_translation_stopped() {
        let body = |period, stops| spending_notice_labels(Some("en"), period, stops).body;
        let told = body(SpendingPeriodDto::Month, true);
        assert_ne!(told, body(SpendingPeriodDto::Month, false));
        assert_ne!(told, body(SpendingPeriodDto::Day, true));
    }

    #[test]
    fn every_locale_has_the_startup_texts() {
        for (code, _) in LOCALES {
            for key in ["title", "failed"] {
                assert!(
                    lookup(code, "startup", key).is_some(),
                    "{code}: startup.{key}"
                );
            }
            let failed = lookup(code, "startup", "failed").unwrap();
            assert!(failed.contains("{{folder}}"), "{code}: startup.failed");
        }
    }

    #[test]
    fn every_error_code_is_translated() {
        let shell = [
            crate::error::ShellError::InvalidArgument,
            crate::error::ShellError::EngineStopped,
            crate::error::ShellError::ShortcutInvalid,
            crate::error::ShellError::ShortcutTaken,
            crate::error::ShellError::ShortcutDuplicate,
            crate::error::ShellError::ShortcutUnavailable,
        ];
        let codes = anyvox_core::error::ErrorCode::ALL
            .iter()
            .map(|code| code.as_str())
            .chain(shell.iter().map(|error| error.code()))
            .chain(crate::cable_setup::CableError::ALL.map(|error| error.code()))
            .chain(["unknown"]);
        for code in codes {
            for (locale, _) in LOCALES {
                assert!(
                    lookup(locale, "errors", code).is_some(),
                    "{locale}: errors.{code}"
                );
            }
        }
    }

    #[test]
    fn labels_follow_the_setting() {
        assert_eq!(tray_labels(Some("fr")).quit, "Quitter");
        assert_eq!(tray_labels(Some("en")).quit, "Quit");
    }
}
