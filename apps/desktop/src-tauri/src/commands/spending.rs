//! Spending thresholds, and what reaching them does. The monthly one is set
//! by [`super::settings::set_monthly_cap`].

use anyvox_core::api::command::EngineCommand;
use anyvox_core::metrics::cost::UsdMicros;

use crate::error::ShellError;
use crate::shell::Shell;

/// Sets (micro-dollars) or clears (`None` or zero) the daily threshold.
pub fn set_daily_cap(shell: &Shell, cap_usd_micros: Option<u64>) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetDailyCap(cap_usd_micros.map(UsdMicros)))
}

/// Chooses whether reaching the monthly threshold stops translation.
pub fn set_stop_at_cap(shell: &Shell, enabled: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetStopAtCap(enabled))
}

/// Chooses whether a threshold reached shows a Windows notification.
pub fn set_notify_spending(shell: &Shell, enabled: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetNotifySpending(enabled))
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_daily_cap(
        shell: State<'_, Shell>,
        cap_usd_micros: Option<u64>,
    ) -> Result<(), ShellError> {
        super::set_daily_cap(&shell, cap_usd_micros)
    }

    #[tauri::command]
    pub fn set_stop_at_cap(shell: State<'_, Shell>, enabled: bool) -> Result<(), ShellError> {
        super::set_stop_at_cap(&shell, enabled)
    }

    #[tauri::command]
    pub fn set_notify_spending(shell: State<'_, Shell>, enabled: bool) -> Result<(), ShellError> {
        super::set_notify_spending(&shell, enabled)
    }
}
