//! The places of the main window, the bubble, the subtitles and the typed
//! translation, kept from one launch to the next: read before the first window opens, written when a window
//! closes or loses the focus (so a shutdown of Windows loses nothing) and
//! when Anyvox stops. Written only when a place changed.

use std::sync::{Mutex, PoisonError};

use anyvox_store::window_places_file::{CornerPlace, MainPlace, WindowPlaces};
use anyvox_store::{DataDir, JsonWindowPlaces};
use tauri::{AppHandle, Manager, PhysicalPosition};

use crate::bubble_window::BubblePosition;
use crate::main_placement::{MainPlacement, Place};
use crate::placement::Rect;
use crate::subtitles_window::SubtitlesPosition;
use crate::typed_window::TypedPosition;

/// The file, and what it holds.
struct SavedPlaces {
    file: JsonWindowPlaces,
    saved: Mutex<WindowPlaces>,
}

/// Reads the places of the last run, for the windows to open there.
pub fn load(app: &AppHandle, dir: &DataDir) {
    let file = JsonWindowPlaces::new(dir);
    let places = file.load();
    if let (Some(main), Some(memory)) = (places.main, app.try_state::<MainPlacement>()) {
        memory.set(Place {
            rect: Rect::new(main.x, main.y, main.width, main.height),
            scale: main.scale,
        });
    }
    if let (Some(bubble), Some(memory)) = (places.bubble, app.try_state::<BubblePosition>()) {
        memory.set(PhysicalPosition::new(bubble.x, bubble.y));
    }
    if let (Some(subtitles), Some(memory)) =
        (places.subtitles, app.try_state::<SubtitlesPosition>())
    {
        memory.set(PhysicalPosition::new(subtitles.x, subtitles.y));
    }
    if let (Some(typed), Some(memory)) = (places.typed, app.try_state::<TypedPosition>()) {
        memory.set(PhysicalPosition::new(typed.x, typed.y));
    }
    app.manage(SavedPlaces {
        file,
        saved: Mutex::new(places),
    });
}

fn corner(position: PhysicalPosition<i32>) -> CornerPlace {
    CornerPlace {
        x: position.x,
        y: position.y,
    }
}

/// Writes the places the windows remember, if one changed.
pub fn save(app: &AppHandle) {
    let Some(store) = app.try_state::<SavedPlaces>() else {
        return;
    };
    // Locked before the places are read: an older one never lands last.
    let mut saved = store.saved.lock().unwrap_or_else(PoisonError::into_inner);
    let places = WindowPlaces {
        main: app
            .try_state::<MainPlacement>()
            .and_then(|memory| memory.get())
            .map(|place| MainPlace {
                x: place.rect.x,
                y: place.rect.y,
                width: place.rect.width,
                height: place.rect.height,
                scale: place.scale,
            }),
        bubble: app
            .try_state::<BubblePosition>()
            .and_then(|memory| memory.get())
            .map(corner),
        subtitles: app
            .try_state::<SubtitlesPosition>()
            .and_then(|memory| memory.get())
            .map(corner),
        typed: app
            .try_state::<TypedPosition>()
            .and_then(|memory| memory.get())
            .map(corner),
    };
    if *saved == places {
        return;
    }
    match store.file.save(places) {
        Ok(()) => *saved = places,
        Err(code) => log::warn!("window places not saved: {code}"),
    }
}
