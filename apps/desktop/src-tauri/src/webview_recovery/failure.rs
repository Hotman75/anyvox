//! What failed in a web view, as WebView2 reports it, and what brings the
//! window back.

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
};

/// A failed process of a window's web view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The browser process is gone: the web view is dead for good.
    BrowserExited,
    /// The page's process is gone: the web view shows an error page.
    RendererExited,
    /// The page's process no longer answers.
    RendererUnresponsive,
    /// Another process (GPU, utility, frame...): WebView2 starts it again
    /// by itself. Its kind, as WebView2 numbers it.
    Other(i32),
}

/// What brings the window back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    /// A new window, with a new web view.
    Recreate,
    /// The same web view loads the page again.
    Reload,
    /// Nothing to do.
    None,
}

impl Failure {
    /// The failure WebView2 reports as `kind`.
    pub fn from_kind(kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> Self {
        match kind {
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => Self::BrowserExited,
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Self::RendererExited,
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                Self::RendererUnresponsive
            }
            COREWEBVIEW2_PROCESS_FAILED_KIND(other) => Self::Other(other),
        }
    }

    /// What brings the window back after this failure.
    pub fn recovery(self) -> Recovery {
        match self {
            Self::BrowserExited => Recovery::Recreate,
            Self::RendererExited | Self::RendererUnresponsive => Recovery::Reload,
            Self::Other(_) => Recovery::None,
        }
    }

    /// Code written in the logs.
    pub fn code(self) -> &'static str {
        match self {
            Self::BrowserExited => "browser_exited",
            Self::RendererExited => "renderer_exited",
            Self::RendererUnresponsive => "renderer_unresponsive",
            Self::Other(_) => "other_process_exited",
        }
    }
}

#[cfg(test)]
mod tests {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED,
    };

    use super::*;

    #[test]
    fn a_dead_browser_rebuilds_the_window() {
        let failure = Failure::from_kind(COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED);
        assert_eq!(failure, Failure::BrowserExited);
        assert_eq!(failure.recovery(), Recovery::Recreate);
    }

    #[test]
    fn a_dead_or_hung_page_is_reloaded() {
        for kind in [
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
        ] {
            assert_eq!(Failure::from_kind(kind).recovery(), Recovery::Reload);
        }
    }

    #[test]
    fn processes_webview2_restarts_are_left_alone() {
        for kind in [
            COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND(42),
        ] {
            let failure = Failure::from_kind(kind);
            assert_eq!(failure, Failure::Other(kind.0));
            assert_eq!(failure.recovery(), Recovery::None);
        }
    }
}
