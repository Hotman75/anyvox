//! Windows notification shown when a spending threshold is reached, if the
//! user wants it. Sent from Rust only: no webview is granted the plugin.

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::dto::usage::SpendingPeriodDto;
use crate::labels::spending_notice_labels;
use crate::shell::Shell;

/// Tells that the threshold of `period` is reached.
pub fn show(app: &AppHandle, period: SpendingPeriodDto) {
    let Some(shell) = app.try_state::<Shell>() else {
        return;
    };
    let settings = shell.engine().snapshot().settings;
    if !settings.notify_spending {
        return;
    }
    let language = settings.ui_language.as_ref().map(|code| code.as_str());
    let labels = spending_notice_labels(language, period, settings.stop_at_cap);
    let shown = app
        .notification()
        .builder()
        .title(labels.title)
        .body(labels.body)
        .show();
    if shown.is_err() {
        log::warn!("spending notification not shown");
    }
}
