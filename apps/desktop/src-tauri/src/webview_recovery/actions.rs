//! Reloads or rebuilds a window whose web view failed, within the allowed
//! attempts, never while the application exits; a rebuilt window declares
//! its new browser process (see [`crate::webview_process`]) and is shown as
//! the one it replaces was, without taking the focus it did not have.

use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::attempts::{Decision, RecoveryAttempts};
use super::failure::{Failure, Recovery};
use super::reopen::may_reopen;
use crate::bubble_window::{self, BUBBLE};
use crate::exiting::Exiting;
use crate::main_placement;
use crate::reveal::Reveal;
use crate::shell::Shell;
use crate::subtitles_window::{self, SUBTITLES};
use crate::text_visibility;
use crate::typed_window::{self, TYPED};
use crate::window::{self, MAIN};

/// How long a destroyed window may take to be gone before it is rebuilt.
const GONE_WAIT: Duration = Duration::from_secs(3);
const GONE_POLL: Duration = Duration::from_millis(50);

/// `failure` happened in the web view of the window labelled `label`.
/// Called from WebView2's handler: the work is done on another thread, so
/// WebView2 is never re-entered from its own event.
pub fn on_failure(app: &AppHandle, label: &str, failure: Failure) {
    let recovery = failure.recovery();
    if recovery == Recovery::None {
        log::info!("web view process failed in {label}: {}", failure.code());
        return;
    }
    log::warn!("web view process failed in {label}: {}", failure.code());
    if is_exiting(app) {
        log::info!("web view not recovered in {label}: exiting");
        return;
    }
    let decision = app
        .try_state::<RecoveryAttempts>()
        .map_or(Decision::GivenUp, |attempts| {
            attempts.decide(label, recovery, Instant::now())
        });
    match decision {
        Decision::Go => {}
        Decision::TooSoon => {
            log::info!("web view reload already under way in {label}");
            return;
        }
        Decision::GivenUp => {
            log::error!("web view recovery given up in {label}");
            text_visibility::page_lost(app, label);
            return;
        }
    }
    let app = app.clone();
    let window = label.to_owned();
    let spawned = thread::Builder::new()
        .name("webview-recovery".into())
        .spawn(move || match recovery {
            Recovery::Reload => reload(&app, &window),
            Recovery::Recreate => recreate(&app, &window),
            Recovery::None => {}
        });
    if spawned.is_err() {
        log::error!("web view recovery not started in {label}");
    }
}

/// Whether the application is exiting, or restarting for an update: its
/// windows close for good.
fn is_exiting(app: &AppHandle) -> bool {
    let exiting = app
        .try_state::<Exiting>()
        .is_some_and(|exiting| exiting.is_marked());
    let updating = app
        .try_state::<Shell>()
        .is_some_and(|shell| shell.is_installing());
    exiting || updating
}

/// Loads the page again in the same web view. What the dead page owned is
/// released first: the new one asks again for what it needs. The browser
/// process is the same: its declaration still holds. If the page cannot be
/// reloaded, the window is rebuilt, never left half released.
fn reload(app: &AppHandle, label: &str) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    release_page(app, label);
    if window.reload().is_err() {
        log::error!("web view not reloaded in {label}: rebuilt");
        recreate(app, label);
        return;
    }
    log::info!("web view reloaded in {label}");
}

/// Destroys the window, waits until it is gone, then opens it again: the
/// new window has a new web view and declares its browser process.
fn recreate(app: &AppHandle, label: &str) {
    let Some(old) = app.get_webview_window(label) else {
        return;
    };
    let reveal = Reveal::of(&old);
    match label {
        MAIN => {
            // Reopened exactly there.
            main_placement::remember(&old);
            let _ = old.destroy();
        }
        BUBBLE => bubble_window::close(app),
        SUBTITLES => subtitles_window::close(app),
        TYPED => typed_window::close(app),
        _ => return,
    }
    if !wait_gone(app, label) {
        log::error!("web view not rebuilt in {label}: window still there");
        return;
    }
    let opener = app.clone();
    let reopened = label.to_owned();
    let asked = app.run_on_main_thread(move || reopen(&opener, &reopened, reveal));
    if asked.is_err() {
        log::error!("web view not rebuilt in {label}: window not asked");
    }
}

/// Opens the window labelled `label` again, shown as `reveal` says, unless
/// the application is exiting, the other window took its turn or it is back
/// already.
fn reopen(app: &AppHandle, label: &str, reveal: Reveal) {
    if is_exiting(app) {
        log::info!("web view not rebuilt in {label}: exiting");
        return;
    }
    if !may_reopen(label, |other| app.get_webview_window(other).is_some()) {
        log::info!("web view not rebuilt in {label}: another window is shown");
        return;
    }
    match label {
        MAIN => window::open_as(app, reveal),
        // Never left without a window.
        BUBBLE if !bubble_window::open_as(app, reveal) => window::open_as(app, reveal),
        // Unless turned off meanwhile.
        SUBTITLES => subtitles_window::open_as(app, reveal),
        TYPED => typed_window::open_as(app, reveal),
        _ => {}
    }
    log::info!("web view rebuilt in {label}");
}

/// Waits until the window labelled `label` is gone; `false` if it is still
/// there after [`GONE_WAIT`].
fn wait_gone(app: &AppHandle, label: &str) -> bool {
    let start = Instant::now();
    while app.get_webview_window(label).is_some() {
        if start.elapsed() >= GONE_WAIT {
            return false;
        }
        thread::sleep(GONE_POLL);
    }
    true
}

/// Releases what the page of the window labelled `label` owned.
fn release_page(app: &AppHandle, label: &str) {
    let Some(shell) = app.try_state::<Shell>() else {
        return;
    };
    match label {
        MAIN => window::release_page(app, &shell),
        BUBBLE => bubble_window::release_page(&shell),
        _ => {}
    }
}
