//! Listens to a window's web view for a failed process (WebView2's
//! `ProcessFailed` event).
#![allow(unsafe_code)]

use tauri::webview::PlatformWebview;
use tauri::{AppHandle, Manager, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND;
use webview2_com::ProcessFailedEventHandler;

use super::actions;
use super::failure::Failure;

/// Brings `window` back whenever a process of its web view fails. The
/// handler lives as long as the web view.
pub fn watch(window: &WebviewWindow) {
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    let asked = window.with_webview(move |webview| {
        if subscribe(&webview, app, label).is_err() {
            log::warn!("web view failures not watched");
        }
    });
    if asked.is_err() {
        log::warn!("web view failures not asked");
    }
}

/// Adds the `ProcessFailed` handler to `webview`.
fn subscribe(
    webview: &PlatformWebview,
    app: AppHandle,
    label: String,
) -> windows::core::Result<()> {
    let controller = webview.controller();
    // SAFETY: called on the window's thread, where `with_webview` runs; the
    // controller is a live COM reference.
    let core = unsafe { controller.CoreWebView2() }?;
    let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        // SAFETY: `args` is the live event argument WebView2 passed to this
        // handler; `kind` is a writable local that outlives the call.
        unsafe { args.ProcessFailedKind(&mut kind) }?;
        actions::on_failure(&app, &label, Failure::from_kind(kind));
        Ok(())
    }));
    let mut token = 0_i64;
    // SAFETY: as above; `token` is a writable local that outlives the call.
    unsafe { core.add_ProcessFailed(&handler, &mut token) }
}
