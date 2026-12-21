//! Brings a window back when its web view's process fails (WebView2 crashed
//! or hung): the page is reloaded, or the window rebuilt if the whole
//! browser process is gone. The engine keeps running meanwhile; the new page
//! reads its snapshot, then listens, as any new window does.
//!
//! A few attempts per window and per minute at most (see [`attempts`]): a
//! web view that keeps failing is left as it is rather than looped on.

pub mod actions;
pub mod attempts;
pub mod failure;
pub mod reopen;
pub mod subscribe;

pub use attempts::RecoveryAttempts;
pub use subscribe::watch;
