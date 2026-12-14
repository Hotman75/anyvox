//! Tells the audio adapter which browser process runs the windows' web view
//! (WebView2 starts it, with its audio process, below Anyvox): its tree is
//! Anyvox's own sound, left out of the applications to translate. Other
//! processes Anyvox starts (the default browser, the file explorer) stay
//! listed. Found by the web view's own report, never by executable name.
#![allow(unsafe_code)]

use tauri::WebviewWindow;
use tauri::webview::PlatformWebview;

/// Asks `window`'s web view for its browser process and declares it to the
/// audio adapter. If the id cannot be read, only Anyvox's own process and
/// executable are left out.
pub fn declare_own(window: &WebviewWindow) {
    let asked = window.with_webview(|webview| match browser_process_id(&webview) {
        Some(pid) => {
            anyvox_audio_win::set_own_process_roots(&[pid]);
            log::debug!("web view browser process declared: {pid}");
        }
        None => log::warn!("web view browser process unknown"),
    });
    if asked.is_err() {
        log::warn!("web view browser process not asked");
    }
}

/// Id of the web view's browser process, if WebView2 reports one.
fn browser_process_id(webview: &PlatformWebview) -> Option<u32> {
    let core = webview.controller();
    // SAFETY: called on the window's thread, where `with_webview` runs; the
    // controller is a live COM reference, and `pid` a writable local.
    let core = unsafe { core.CoreWebView2() }.ok()?;
    let mut pid = 0_u32;
    // SAFETY: as above; `pid` outlives the call.
    unsafe { core.BrowserProcessId(&mut pid) }.ok()?;
    (pid != 0).then_some(pid)
}
