//! The places of the main window and of the bubble, kept from one launch to
//! the next: read before the first window opens, written when a window
//! closes or loses the focus (so a shutdown of Windows loses nothing) and
//! when Anyvox stops. Written only when a place changed.

use std::sync::{Mutex, PoisonError};

use anyvox_store::window_places_file::{BubblePlace, MainPlace, WindowPlaces};
use anyvox_store::{DataDir, JsonWindowPlaces};
use tauri::{AppHandle, Manager, PhysicalPosition};

use crate::bubble_window::BubblePosition;
use crate::main_placement::{MainPlacement, Place};
use crate::placement::Rect;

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
    app.manage(SavedPlaces {
        file,
        saved: Mutex::new(places),
    });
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
            .map(|position| BubblePlace {
                x: position.x,
                y: position.y,
            }),
    };
    if *saved == places {
        return;
    }
    match store.file.save(places) {
        Ok(()) => *saved = places,
        Err(code) => log::warn!("window places not saved: {code}"),
    }
}
