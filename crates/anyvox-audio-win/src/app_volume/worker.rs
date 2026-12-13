//! Body of the volume thread (MTA). It keeps, per application, the levels
//! of the last ramp step it really applied: a later step and the restore
//! compare the sessions with those (never with a step that failed), so only
//! a change by the user counts as one. Ramp steps reuse the sessions found
//! within [`REFRESH`] (found again after a failure) and leave their outcome
//! for the next step; reads, writes and restores look the sessions up
//! afresh.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::app_levels::AppLevels;
use anyvox_core::ports::app_volume::{RampOutcome, RestoreOutcome};

use super::sessions::{SessionVolume, app_volumes, read_levels, write_levels};
use crate::com::join_mta;

/// How long the volume controls of an application are kept for ramp steps
/// before being found again.
const REFRESH: Duration = Duration::from_secs(2);

pub(super) type Reply<T> = SyncSender<Result<T, ErrorCode>>;

/// Outcome of the ramp steps done since the last pick-up, with the
/// application they were for.
pub(super) type Outcome = Arc<Mutex<Option<(AppId, RampOutcome)>>>;

pub(super) enum Request {
    Read(AppId, Reply<Option<AppLevels>>),
    Write(AppId, AppLevels, Reply<bool>),
    /// One ramp step; `first` sets the levels whatever they are.
    Ramp {
        app: AppId,
        first: bool,
        levels: AppLevels,
    },
    Restore {
        app: AppId,
        original: AppLevels,
        reply: Reply<RestoreOutcome>,
    },
    Stop,
}

/// Volume controls of one application, as found at one instant.
struct Cached {
    app: AppId,
    volumes: Vec<SessionVolume>,
    found: Instant,
}

/// State of the volume thread.
#[derive(Default)]
struct Worker {
    cache: Option<Cached>,
    /// Levels of the last ramp step really applied, per application.
    applied: HashMap<AppId, AppLevels>,
}

/// Runs the volume thread until [`Request::Stop`].
pub(super) fn serve(incoming: &Receiver<Request>, outcome: &Outcome) {
    let com = join_mta();
    let mut worker = Worker::default();
    while let Ok(request) = incoming.recv() {
        match request {
            Request::Read(app, reply) => {
                let answer = match &com {
                    Ok(_) => worker.with_fresh_volumes(&app, read_levels),
                    Err(code) => Err(*code),
                };
                let _ = reply.send(answer);
            }
            Request::Write(app, levels, reply) => {
                let answer = match &com {
                    Ok(_) => {
                        worker.with_fresh_volumes(&app, |volumes| write_levels(volumes, &levels))
                    }
                    Err(code) => Err(*code),
                };
                let _ = reply.send(answer);
            }
            Request::Ramp { app, first, levels } => {
                let step = match &com {
                    Ok(_) => worker.ramp(&app, first, &levels),
                    Err(code) => RampOutcome::Failed(*code),
                };
                record_outcome(outcome, app, step);
            }
            Request::Restore {
                app,
                original,
                reply,
            } => {
                forget_outcome(outcome, &app);
                let answer = match &com {
                    Ok(_) => worker.restore(&app, &original),
                    Err(code) => Err(*code),
                };
                let _ = reply.send(answer);
            }
            Request::Stop => break,
        }
    }
    // The volume controls go before the thread leaves the MTA.
    drop(worker);
    drop(com);
}

impl Worker {
    /// One ramp step: sets `levels` unless the sessions moved away from the
    /// last step applied.
    fn ramp(&mut self, app: &AppId, first: bool, levels: &AppLevels) -> RampOutcome {
        if first {
            self.applied.remove(app);
        }
        let applied = self.applied.get(app).cloned();
        let step = self.with_volumes(app, |volumes| {
            let Some(current) = read_levels(volumes)? else {
                return Ok(RampOutcome::NoSession);
            };
            if applied.as_ref().is_some_and(|a| current.departs_from(a)) {
                return Ok(RampOutcome::TakenOver);
            }
            Ok(if write_levels(volumes, levels)? {
                RampOutcome::Applied
            } else {
                RampOutcome::NoSession
            })
        });
        match step {
            Ok(RampOutcome::Applied) => {
                self.applied.insert(app.clone(), levels.clone());
                RampOutcome::Applied
            }
            Ok(RampOutcome::TakenOver) => {
                self.applied.remove(app);
                RampOutcome::TakenOver
            }
            Ok(other) => other,
            Err(code) => RampOutcome::Failed(code),
        }
    }

    /// Sets `original` back unless the sessions moved away from the last
    /// step applied (then the user's levels stay).
    fn restore(&mut self, app: &AppId, original: &AppLevels) -> Result<RestoreOutcome, ErrorCode> {
        let applied = self.applied.remove(app);
        self.with_fresh_volumes(app, |volumes| {
            let Some(current) = read_levels(volumes)? else {
                return Ok(RestoreOutcome::NoSession);
            };
            if applied.as_ref().is_some_and(|a| current.departs_from(a)) {
                return Ok(RestoreOutcome::KeptByUser);
            }
            Ok(if write_levels(volumes, original)? {
                RestoreOutcome::Restored
            } else {
                RestoreOutcome::NoSession
            })
        })
    }

    /// Runs `job` on the sessions of `app` looked up now.
    fn with_fresh_volumes<T>(
        &mut self,
        app: &AppId,
        job: impl Fn(&[SessionVolume]) -> Result<T, ErrorCode>,
    ) -> Result<T, ErrorCode> {
        self.cache = None;
        self.with_volumes(app, job)
    }

    /// Runs `job` on the volume controls of `app`, found again if stale or
    /// if it fails once.
    fn with_volumes<T>(
        &mut self,
        app: &AppId,
        job: impl Fn(&[SessionVolume]) -> Result<T, ErrorCode>,
    ) -> Result<T, ErrorCode> {
        let fresh = self
            .cache
            .as_ref()
            .is_some_and(|c| &c.app == app && c.found.elapsed() < REFRESH);
        if fresh
            && let Some(cached) = self.cache.as_ref()
            && let Ok(answer) = job(&cached.volumes)
        {
            return Ok(answer);
        }
        self.cache = None;
        let volumes = app_volumes(app)?;
        let cached = self.cache.insert(Cached {
            app: app.clone(),
            volumes,
            found: Instant::now(),
        });
        job(&cached.volumes)
    }
}

pub(super) fn lock(outcome: &Outcome) -> MutexGuard<'_, Option<(AppId, RampOutcome)>> {
    outcome.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Adds a ramp step's outcome to those not picked up yet for `app` (those
/// of another application are dropped).
fn record_outcome(outcome: &Outcome, app: AppId, step: RampOutcome) {
    let mut known = lock(outcome);
    let merged = match known.take() {
        Some((done, before)) if done == app => before.merge(step),
        _ => step,
    };
    *known = Some((app, merged));
}

/// Drops the ramp outcomes of `app` not picked up yet: its lowering ends.
fn forget_outcome(outcome: &Outcome, app: &AppId) {
    let mut known = lock(outcome);
    if known.as_ref().is_some_and(|(done, _)| done == app) {
        *known = None;
    }
}
