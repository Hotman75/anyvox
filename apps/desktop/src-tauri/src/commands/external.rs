//! Pages opened in the default browser. The interface never sends an
//! address: each page is a constant here, so a compromised page cannot open
//! anything else.

/// Google's page where a Gemini API key is created.
pub const API_KEY_PAGE: &str = "https://aistudio.google.com/apikey";

/// VB-Audio's page where the virtual cable is downloaded.
pub const CABLE_PAGE: &str = "https://vb-audio.com/Cable/";

/// Microsoft's page of the Visual C++ libraries.
pub const VISUAL_CPP_PAGE: &str =
    "https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist";

/// Tauri wrappers.
pub mod ipc {
    use tauri::AppHandle;
    use tauri_plugin_opener::OpenerExt;

    use crate::error::ShellError;

    /// Opens Google's API key page in the default browser.
    #[tauri::command]
    pub fn open_api_key_page(app: AppHandle) -> Result<(), ShellError> {
        open(&app, super::API_KEY_PAGE)
    }

    /// Opens VB-Audio's page of the virtual cable in the default browser.
    #[tauri::command]
    pub fn open_cable_page(app: AppHandle) -> Result<(), ShellError> {
        open(&app, super::CABLE_PAGE)
    }

    /// Opens Microsoft's page of the Visual C++ libraries in the default
    /// browser.
    #[tauri::command]
    pub fn open_visual_cpp_page(app: AppHandle) -> Result<(), ShellError> {
        open(&app, super::VISUAL_CPP_PAGE)
    }

    fn open(app: &AppHandle, page: &'static str) -> Result<(), ShellError> {
        app.opener().open_url(page, None::<&str>).map_err(|error| {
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

    #[test]
    fn the_visual_cpp_page_is_microsoft_over_https() {
        assert!(VISUAL_CPP_PAGE.starts_with("https://learn.microsoft.com/"));
    }

    #[test]
    fn the_cable_page_is_vb_audio_over_https() {
        assert_eq!(CABLE_PAGE, "https://vb-audio.com/Cable/");
    }
}
