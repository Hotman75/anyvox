//! [`UpdateSource`] over Tauri's updater plugin, which requests the manifest
//! and the installer, verifies the signature (key, version) and starts the
//! installer. Its address, key and rules are in `tauri.conf.json`.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::async_runtime::block_on;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Error as PluginError, Update, UpdaterExt};

use crate::updates::UpdateError;
use crate::updates::source::{Offer, UpdateSource};

/// Longest request for the manifest (the download has no such limit).
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);

/// Longest wait for a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Longest silence of the server, during the download too.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Looks for updates with the plugin of `app`.
pub struct PluginSource<R: Runtime> {
    app: AppHandle<R>,
    shut_down: Arc<dyn Fn() + Send + Sync>,
}

impl<R: Runtime> fmt::Debug for PluginSource<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PluginSource").finish_non_exhaustive()
    }
}

impl<R: Runtime> PluginSource<R> {
    /// `shut_down` stops the engine: the plugin ends the process itself, so
    /// Tauri's exit event never comes.
    pub fn new(app: AppHandle<R>, shut_down: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            app,
            shut_down: Arc::new(shut_down),
        }
    }
}

impl<R: Runtime> UpdateSource for PluginSource<R> {
    fn check(&self) -> Result<Option<Arc<dyn Offer>>, UpdateError> {
        let stopped = Arc::new(AtomicBool::new(false));
        let app = self.app.clone();
        let shut_down = Arc::clone(&self.shut_down);
        let flag = Arc::clone(&stopped);
        let updater = self
            .app
            .updater_builder()
            .timeout(CHECK_TIMEOUT)
            .configure_client(|client| {
                client
                    .connect_timeout(CONNECT_TIMEOUT)
                    .read_timeout(READ_TIMEOUT)
            })
            .on_before_exit(move || {
                flag.store(true, Ordering::Release);
                shut_down();
                app.cleanup_before_exit();
            })
            .build()
            .map_err(|error| reason(&error))?;
        let update = block_on(updater.check()).map_err(|error| reason(&error))?;
        Ok(update.map(|update| {
            Arc::new(PluginOffer {
                app: self.app.clone(),
                update,
                stopped,
            }) as Arc<dyn Offer>
        }))
    }
}

struct PluginOffer<R: Runtime> {
    app: AppHandle<R>,
    update: Update,
    /// Set once the application was stopped for the installer.
    stopped: Arc<AtomicBool>,
}

impl<R: Runtime> Offer for PluginOffer<R> {
    fn version(&self) -> &str {
        &self.update.version
    }

    fn download(&self, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<Vec<u8>, UpdateError> {
        let mut received = 0_u64;
        let on_chunk = |length: usize, total| {
            received = received.saturating_add(length as u64);
            progress(received, total);
        };
        block_on(self.update.download(on_chunk, || ())).map_err(|error| reason(&error))
    }

    fn install(&self, installer: Vec<u8>) -> Result<(), UpdateError> {
        let result = self.update.install(installer);
        if result.is_err() && self.stopped.load(Ordering::Acquire) {
            // Windows refused to start the installer and the engine is
            // already stopped: start afresh rather than stay without it.
            log::error!("updates: installer not started, restarting");
            self.app.request_restart();
        }
        result.map_err(|error| reason(&error))
    }
}

/// The plugin's error as a reason. Its text (addresses, paths) is not kept.
fn reason(error: &PluginError) -> UpdateError {
    match error {
        // Not `ReleaseNotFound` (no full release published yet): asking again
        // within the hour would not help, the next day will do.
        PluginError::Reqwest(_) | PluginError::Network(_) => UpdateError::Unreachable,
        PluginError::Minisign(_)
        | PluginError::Base64(_)
        | PluginError::SignatureUtf8(_)
        | PluginError::SignedVersionMismatch { .. }
        | PluginError::MissingSignedVersion => UpdateError::Untrusted,
        _ => UpdateError::Failed,
    }
}
