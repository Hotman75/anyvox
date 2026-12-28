//! Commands about the calling window, the floating bubble and the settings.

use crate::error::ShellError;
use crate::shell::Shell;

/// Starts or stops level frames for the window labelled `window`.
pub fn set_levels_subscribed(
    shell: &Shell,
    window: &str,
    subscribed: bool,
) -> Result<(), ShellError> {
    if subscribed {
        shell.levels().subscribe(window)
    } else {
        shell.levels().unsubscribe(window)
    }
}

/// Checks a settings section name sent by the interface.
pub fn settings_section(section: Option<String>) -> Result<String, ShellError> {
    let section = section.unwrap_or_else(|| crate::settings_page::SECTIONS[0].to_owned());
    if crate::settings_page::is_section(&section) {
        Ok(section)
    } else {
        Err(ShellError::InvalidArgument)
    }
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::{AppHandle, State, WebviewWindow};

    use crate::bubble_fit::{self, BubbleRoom};
    use crate::error::ShellError;
    use crate::floating;
    use crate::main_fit;
    use crate::settings_page;
    use crate::settings_requests::SettingsRequests;
    use crate::shell::Shell;

    /// Floating mode: the bubble replaces the main window. Async, as
    /// creating a window from a synchronous command deadlocks on Windows.
    #[tauri::command]
    pub async fn show_bubble_window(app: AppHandle) {
        floating::to_bubble(&app);
    }

    /// Back from the bubble: the main window replaces it (async, as above).
    #[tauri::command]
    pub async fn show_main_window(app: AppHandle) {
        floating::to_main(&app);
    }

    /// Sizes the bubble window, raised `lift` above the bubble (logical
    /// pixels) while its language panel shows above it.
    #[tauri::command]
    pub fn fit_bubble(
        app: AppHandle,
        window: WebviewWindow,
        width: f64,
        height: f64,
        lift: f64,
    ) -> Result<(), ShellError> {
        bubble_fit::fit(&app, &window, width, height, lift)
    }

    /// Makes the main window high enough for what it shows (logical pixels).
    #[tauri::command]
    pub fn fit_main(app: AppHandle, window: WebviewWindow, height: f64) -> Result<(), ShellError> {
        main_fit::fit(&app, &window, height)
    }

    /// Makes the main window wider by the panel it shows beside (logical
    /// pixels); 0 without one.
    #[tauri::command]
    pub fn widen_main(
        app: AppHandle,
        window: WebviewWindow,
        beside: f64,
    ) -> Result<(), ShellError> {
        main_fit::widen(&app, &window, beside)
    }

    /// Room above and below the bubble on its screen; `None` if unknown.
    #[tauri::command]
    pub fn bubble_room(app: AppHandle, window: WebviewWindow) -> Option<BubbleRoom> {
        bubble_fit::room(&app, &window)
    }

    /// Opens the settings on `section` (their list when absent) in the main
    /// window (async, as above: it may have to be created).
    #[tauri::command]
    pub async fn open_settings(
        app: AppHandle,
        requests: State<'_, SettingsRequests>,
        section: Option<String>,
    ) -> Result<(), ShellError> {
        let section = super::settings_section(section)?;
        settings_page::open(&app, &requests, &section);
        Ok(())
    }

    /// Section waiting to be shown, if any: taken by the main window once it
    /// listens for later requests (one sent while it loaded reached nobody).
    #[tauri::command]
    pub fn take_settings_section(requests: State<'_, SettingsRequests>) -> Option<String> {
        requests.take()
    }

    #[tauri::command]
    pub fn set_levels_subscribed(
        shell: State<'_, Shell>,
        window: WebviewWindow,
        subscribed: bool,
    ) -> Result<(), ShellError> {
        super::set_levels_subscribed(&shell, window.label(), subscribed)
    }
}
