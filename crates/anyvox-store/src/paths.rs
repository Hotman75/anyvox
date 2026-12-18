//! Location of Anyvox's data files.
//!
//! The standard folder is `%LOCALAPPDATA%\Anyvox`: settings hold device
//! identifiers that only make sense on this machine, so they do not roam.
//! The API key is never stored here (see [`crate::secrets`]).

use std::path::{Path, PathBuf};

use anyvox_core::error::ErrorCode;

/// Name of the folder created under the local application data folder.
const APP_FOLDER: &str = "Anyvox";

/// File holding the user settings.
const SETTINGS_FILE: &str = "settings.json";

/// File holding the usage totals.
const USAGE_FILE: &str = "usage.json";

/// Last language catalog downloaded and checked.
const LANGUAGE_CATALOG_FILE: &str = "languages.json";

/// Last model file downloaded and checked.
const MODEL_FILE: &str = "model.json";

/// Own volume of the application lowered by the "listen" mode.
const VOLUME_RESTORE_FILE: &str = "volume-restore.json";

/// Where the user left the windows.
const WINDOW_PLACES_FILE: &str = "windows.json";

/// Folder of the files "One voice per person" needs. Named after the voice
/// separation it was first made for: kept, so that nothing is downloaded again.
const SEPARATION_FOLDER: &str = "separation";

/// Folder holding Anyvox's data files. Created on first save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataDir {
    root: PathBuf,
}

impl DataDir {
    /// The standard per-user folder, `%LOCALAPPDATA%\Anyvox`.
    pub fn standard() -> Result<Self, ErrorCode> {
        local_app_data()
            .map(|base| Self::at(base.join(APP_FOLDER)))
            .ok_or(ErrorCode::SettingsUnavailable)
    }

    /// A folder chosen by the caller (tests, portable use).
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The folder itself.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Path of the settings file.
    pub fn settings_path(&self) -> PathBuf {
        self.root.join(SETTINGS_FILE)
    }

    /// Path of the usage file.
    pub fn usage_path(&self) -> PathBuf {
        self.root.join(USAGE_FILE)
    }

    /// Path of the journal of the listened application's own volume.
    pub fn volume_restore_path(&self) -> PathBuf {
        self.root.join(VOLUME_RESTORE_FILE)
    }

    /// Path of the places of the windows.
    pub fn window_places_path(&self) -> PathBuf {
        self.root.join(WINDOW_PLACES_FILE)
    }

    /// Path of the cached language catalog.
    pub fn language_catalog_path(&self) -> PathBuf {
        self.root.join(LANGUAGE_CATALOG_FILE)
    }

    /// Path of the cached model file.
    pub fn model_path(&self) -> PathBuf {
        self.root.join(MODEL_FILE)
    }

    /// Folder of the runtime and the model that tell people apart.
    pub fn separation_path(&self) -> PathBuf {
        self.root.join(SEPARATION_FOLDER)
    }
}

/// `%LOCALAPPDATA%`, or `%USERPROFILE%\AppData\Local` if the former is unset.
fn local_app_data() -> Option<PathBuf> {
    let non_empty = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    non_empty("LOCALAPPDATA").map(PathBuf::from).or_else(|| {
        non_empty("USERPROFILE").map(|home| PathBuf::from(home).join("AppData").join("Local"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_live_in_the_root() {
        let dir = DataDir::at("C:\\data\\Anyvox");
        assert_eq!(
            dir.settings_path(),
            Path::new("C:\\data\\Anyvox\\settings.json")
        );
        assert_eq!(dir.usage_path(), Path::new("C:\\data\\Anyvox\\usage.json"));
        assert_eq!(
            dir.language_catalog_path(),
            Path::new("C:\\data\\Anyvox\\languages.json")
        );
        assert_eq!(dir.model_path(), Path::new("C:\\data\\Anyvox\\model.json"));
        assert_eq!(
            dir.separation_path(),
            Path::new("C:\\data\\Anyvox\\separation")
        );
        assert_eq!(
            dir.volume_restore_path(),
            Path::new("C:\\data\\Anyvox\\volume-restore.json")
        );
        assert_eq!(
            dir.window_places_path(),
            Path::new("C:\\data\\Anyvox\\windows.json")
        );
    }

    #[test]
    fn standard_folder_is_named_after_the_app() {
        let dir = DataDir::standard().expect("LOCALAPPDATA is set on Windows");
        assert_eq!(dir.root().file_name().unwrap(), APP_FOLDER);
    }
}
