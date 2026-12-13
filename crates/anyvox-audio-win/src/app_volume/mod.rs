//! Volume of an application's own sound (its audio sessions, as in the
//! system volume mixer), for the "listen" mode.
//!
//! A dedicated MTA thread ([`worker`]) answers each call. Reading, setting
//! and restoring levels look the application's sessions up afresh (an
//! expired session is never taken for a restored one, a new one is never
//! missed) and the caller waits at most [`REPLY_TIMEOUT`]. Ramp steps do not
//! wait: their outcome is picked up at the next step.

mod sessions;
mod worker;

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::app_levels::AppLevels;
use anyvox_core::ports::app_volume::{AppVolume, RampOutcome, RestoreOutcome};

use worker::{Outcome, Reply, Request, lock, serve};

/// Longest wait for an answer from the volume thread.
const REPLY_TIMEOUT: Duration = Duration::from_millis(500);

/// [`AppVolume`] on the system's per-application session volumes.
pub struct WasapiAppVolume {
    requests: Sender<Request>,
    outcome: Outcome,
    thread: Option<JoinHandle<()>>,
}

impl WasapiAppVolume {
    /// Starts the volume thread.
    pub fn new() -> Result<Self, ErrorCode> {
        let (requests, incoming) = mpsc::channel();
        let outcome = Outcome::default();
        let shared = Arc::clone(&outcome);
        let thread = thread::Builder::new()
            .name("anyvox-app-volume".into())
            .spawn(move || serve(&incoming, &shared))
            .map_err(|_| ErrorCode::Internal)?;
        Ok(Self {
            requests,
            outcome,
            thread: Some(thread),
        })
    }

    fn ask<T>(&self, make: impl FnOnce(Reply<T>) -> Request) -> Result<T, ErrorCode> {
        let (reply, answer) = mpsc::sync_channel(1);
        self.requests
            .send(make(reply))
            .map_err(|_| ErrorCode::AppVolumeUnavailable)?;
        answer
            .recv_timeout(REPLY_TIMEOUT)
            .unwrap_or(Err(ErrorCode::AppVolumeUnavailable))
    }
}

impl AppVolume for WasapiAppVolume {
    fn read(&self, app: &AppId) -> Result<Option<AppLevels>, ErrorCode> {
        self.ask(|reply| Request::Read(app.clone(), reply))
    }

    fn write(&self, app: &AppId, levels: &AppLevels) -> Result<bool, ErrorCode> {
        self.ask(|reply| Request::Write(app.clone(), levels.clone(), reply))
    }

    fn ramp(&self, app: &AppId, expected: Option<&AppLevels>, levels: &AppLevels) -> RampOutcome {
        let request = Request::Ramp {
            app: app.clone(),
            first: expected.is_none(),
            levels: levels.clone(),
        };
        if self.requests.send(request).is_err() {
            return RampOutcome::Failed(ErrorCode::AppVolumeUnavailable);
        }
        match lock(&self.outcome).take() {
            Some((done, outcome)) if &done == app => outcome,
            _ => RampOutcome::Pending,
        }
    }

    fn restore(&self, app: &AppId, original: &AppLevels) -> Result<RestoreOutcome, ErrorCode> {
        self.ask(|reply| Request::Restore {
            app: app.clone(),
            original: original.clone(),
            reply,
        })
    }
}

impl Drop for WasapiAppVolume {
    fn drop(&mut self) {
        let _ = self.requests.send(Request::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl fmt::Debug for WasapiAppVolume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WasapiAppVolume").finish_non_exhaustive()
    }
}
