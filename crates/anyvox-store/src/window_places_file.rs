//! Where the user left the windows, saved as a small versioned JSON file, so
//! they open there again at the next launch. Holds places only.
//!
//! Losing it costs nothing but a window opening at its first place: a file
//! that cannot be read is ignored, then replaced.

use std::path::PathBuf;

use anyvox_core::error::ErrorCode;
use serde::{Deserialize, Serialize};

use crate::json_file;
use crate::paths::DataDir;

/// Schema version written by this module.
const SCHEMA_VERSION: u32 = 1;

/// Places of the windows; `None` for one the user never placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowPlaces {
    /// The main window.
    pub main: Option<MainPlace>,
    /// The floating bubble.
    pub bubble: Option<CornerPlace>,
    /// The subtitle band.
    pub subtitles: Option<CornerPlace>,
    /// The floating typed translation.
    pub typed: Option<CornerPlace>,
}

/// Place and size of the main window, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MainPlace {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
    /// Display scale the size was read at.
    pub scale: f64,
}

/// Top-left corner of a window of fixed size, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CornerPlace {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
}

/// The file itself.
#[derive(Debug, Serialize, Deserialize)]
struct PlacesFile {
    version: u32,
    #[serde(flatten)]
    places: WindowPlaces,
}

/// Reads and writes `windows.json`.
#[derive(Debug)]
pub struct JsonWindowPlaces {
    path: PathBuf,
}

impl JsonWindowPlaces {
    /// Store using the file of `dir`.
    pub fn new(dir: &DataDir) -> Self {
        Self {
            path: dir.window_places_path(),
        }
    }

    /// The saved places; none if the file is missing or unusable.
    pub fn load(&self) -> WindowPlaces {
        match json_file::read::<PlacesFile>(&self.path) {
            Ok(Some(file)) if file.version == SCHEMA_VERSION => file.places,
            _ => WindowPlaces::default(),
        }
    }

    /// Replaces the saved places.
    pub fn save(&self, places: WindowPlaces) -> Result<(), ErrorCode> {
        let file = PlacesFile {
            version: SCHEMA_VERSION,
            places,
        };
        json_file::write_atomic(&self.path, &file).map_err(|_| ErrorCode::SettingsUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> DataDir {
        let root =
            std::env::temp_dir().join(format!("anyvox-store-places-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        DataDir::at(root)
    }

    #[test]
    fn first_run_has_no_place() {
        let store = JsonWindowPlaces::new(&scratch("first-run"));
        assert_eq!(store.load(), WindowPlaces::default());
    }

    #[test]
    fn round_trips() {
        let dir = scratch("round-trip");
        let places = WindowPlaces {
            main: Some(MainPlace {
                x: -900,
                y: 40,
                width: 450,
                height: 800,
                scale: 1.25,
            }),
            bubble: Some(CornerPlace { x: 700, y: -2 }),
            subtitles: Some(CornerPlace { x: 300, y: 900 }),
            typed: Some(CornerPlace { x: 500, y: 400 }),
        };
        JsonWindowPlaces::new(&dir).save(places).unwrap();
        assert_eq!(JsonWindowPlaces::new(&dir).load(), places);
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_file_older_than_the_band_keeps_the_other_places() {
        let dir = scratch("older");
        std::fs::create_dir_all(dir.root()).unwrap();
        std::fs::write(
            dir.window_places_path(),
            r#"{"version":1,"main":null,"bubble":{"x":1,"y":2}}"#,
        )
        .unwrap();
        let read = JsonWindowPlaces::new(&dir).load();
        assert_eq!(read.bubble, Some(CornerPlace { x: 1, y: 2 }));
        assert_eq!(read.subtitles, None);
        assert_eq!(read.typed, None);
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn an_unusable_file_is_ignored_then_replaced() {
        let dir = scratch("garbage");
        std::fs::create_dir_all(dir.root()).unwrap();
        let store = JsonWindowPlaces::new(&dir);
        for text in [
            "not json",
            r#"{"version":9,"bubble":{"x":1,"y":2}}"#,
            r#"{"version":1,"bubble":{"x":"left"}}"#,
        ] {
            std::fs::write(dir.window_places_path(), text).unwrap();
            assert_eq!(store.load(), WindowPlaces::default(), "{text}");
        }
        let places = WindowPlaces {
            main: None,
            bubble: Some(CornerPlace { x: 1, y: 2 }),
            subtitles: None,
            typed: None,
        };
        store.save(places).unwrap();
        assert_eq!(store.load(), places);
        std::fs::remove_dir_all(dir.root()).unwrap();
    }
}
