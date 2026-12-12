//! Pages opened in the default browser. The interface never sends an
//! address: each page is a constant here, so a compromised page cannot open
//! anything else.

/// Google's page where a Gemini API key is created.
pub const API_KEY_PAGE: &str = "https://aistudio.google.com/apikey";

/// Tauri wrappers.
pub mod ipc {
    use tauri::AppHandle;
    use tauri_plugin_opener::OpenerExt;

    use crate::error::ShellError;

    /// Opens Google's API key page in the default browser.
    #[tauri::command]
    pub fn open_api_key_page(app: AppHandle) -> Result<(), ShellError> {
        app.opener()
            .open_url(super::API_KEY_PAGE, None::<&str>)
            .map_err(|error| {
                log::warn!("browser not opened: {error}");
                ShellError::BrowserUnavailable
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_page_is_google_over_https() {
        assert_eq!(API_KEY_PAGE, "https://aistudio.google.com/apikey");
    }
}
