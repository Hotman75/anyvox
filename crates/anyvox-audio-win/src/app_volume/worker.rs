//! Body of the volume thread (MTA). It keeps, per application, the levels
//! it really set on each session by ramp steps: a later step and the
//! restore compare the sessions with those (never with a step that failed,
//! and every session set counts, even one opened during the lowering), so
//! only a change by the user counts as one. Once the user took the volume
//! over, nothing is set any more until a new lowering starts (a first
//! step) or the restore, which then keeps the user's levels.
//!
//! Ramp steps reuse the sessions found within [`REFRESH`] (found again
//! after a failure, the check for the user never run twice on levels half
//! set) and leave their outcome for the next step; steps waiting for the
//! same application are merged into the latest. Reads, writes and restores
//! look the sessions up afresh.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::app_levels::AppLevels;
use anyvox_core::ports::app_volume::{RampOutcome, RestoreOutcome};

use super::sessions::{SessionVolume, Written, app_volumes, read_levels, write_levels};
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

/// What the ramp steps of one lowering left on an application.
#[derive(Debug)]
enum Tracked {
    /// Levels really set on its sessions.
    Applied(AppLevels),
    /// The user changed its volume: nothing is set until a first step.
    TakenOver,
}

/// State of the volume thread.
#[derive(Default)]
struct Worker {
    cache: Option<Cached>,
    tracked: HashMap<AppId, Tracked>,
}

/// Runs the volume thread until [`Request::Stop`].
pub(super) fn serve(incoming: &Receiver<Request>, outcome: &Outcome) {
    let com = join_mta();
    let mut worker = Worker::default();
    let mut next = None;
    while let Some(request) = next.take().or_else(|| incoming.recv().ok()) {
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
                    Ok(_) => worker.with_fresh_volumes(&app, |volumes| {
                        write_levels(volumes, &levels).into_result()
                    }),
                    Err(code) => Err(*code),
                };
                let _ = reply.send(answer);
            }
            Request::Ramp {
                app,
                mut first,
                mut levels,
            } => {
                // Only the latest of the steps waiting is applied: a restore
                // behind them never waits for each.
                while let Ok(queued) = incoming.try_recv() {
                    match queued {
                        Request::Ramp {
                            app: same,
                            first: again,
                            levels: latest,
                        } if same == app => {
                            first |= again;
                            levels = latest;
                        }
                        other => {
                            next = Some(other);
                            break;
                        }
                    }
                }
                if first {
                    // A new lowering: what earlier steps found is stale.
                    forget_outcome(outcome, &app);
                }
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
    /// One ramp step: sets `levels` unless the user took the volume over
    /// (now, or since the last first step). `first` starts a new lowering:
    /// the levels are set whatever they are.
    fn ramp(&mut self, app: &AppId, first: bool, levels: &AppLevels) -> RampOutcome {
        if first {
            self.tracked.remove(app);
        }
        if matches!(self.tracked.get(app), Some(Tracked::TakenOver)) {
            return RampOutcome::TakenOver;
        }
        let current = match self.with_volumes(app, read_levels) {
            Ok(Some(current)) => current,
            Ok(None) => return RampOutcome::NoSession,
            Err(code) => return RampOutcome::Failed(code),
        };
        if self.taken_over(app, &current) {
            self.tracked.insert(app.clone(), Tracked::TakenOver);
            return RampOutcome::TakenOver;
        }
        // Setting the levels again is harmless: once more on sessions found
        // afresh if one failed.
        let mut written = self.write_step(app, levels);
        if !written.as_ref().is_ok_and(|w| w.error.is_none()) {
            self.cache = None;
            written = self.write_step(app, levels);
        }
        match written {
            Ok(Written {
                error: Some(code), ..
            })
            | Err(code) => RampOutcome::Failed(code),
            Ok(written) if written.count > 0 => RampOutcome::Applied,
            Ok(_) => RampOutcome::NoSession,
        }
    }

    /// Sets `original` back unless the user took the volume over during the
    /// lowering (then their levels stay).
    fn restore(&mut self, app: &AppId, original: &AppLevels) -> Result<RestoreOutcome, ErrorCode> {
        let tracked = self.tracked.remove(app);
        if matches!(tracked, Some(Tracked::TakenOver)) {
            return Ok(RestoreOutcome::KeptByUser);
        }
        self.with_fresh_volumes(app, |volumes| {
            let Some(current) = read_levels(volumes)? else {
                return Ok(RestoreOutcome::NoSession);
            };
            if let Some(Tracked::Applied(applied)) = &tracked
                && current.departs_from(applied)
            {
                return Ok(RestoreOutcome::KeptByUser);
            }
            Ok(if write_levels(volumes, original).into_result()? {
                RestoreOutcome::Restored
            } else {
                RestoreOutcome::NoSession
            })
        })
    }

    /// Whether `current` moved away from the levels set on `app`.
    fn taken_over(&self, app: &AppId, current: &AppLevels) -> bool {
        match self.tracked.get(app) {
            Some(Tracked::Applied(applied)) => current.departs_from(applied),
            Some(Tracked::TakenOver) => true,
            None => false,
        }
    }

    /// Sets `levels` on the sessions of `app` and keeps what was really
    /// set, even partly.
    fn write_step(&mut self, app: &AppId, levels: &AppLevels) -> Result<Written, ErrorCode> {
        let written = write_levels(self.volumes(app)?, levels);
        self.record(app, &written, levels.fallback);
        Ok(written)
    }

    /// Adds what a step set to the levels tracked for `app` (replaces them
    /// when every session was set).
    fn record(&mut self, app: &AppId, written: &Written, fallback: f32) {
        let Some(set) = written.levels(fallback) else {
            return;
        };
        match self.tracked.get_mut(app) {
            Some(Tracked::Applied(known)) if written.error.is_some() => {
                known.fallback = set.fallback;
                for session in set.sessions {
                    match known
                        .sessions
                        .iter_mut()
                        .find(|k| k.session == session.session)
                    {
                        Some(known) => known.level = session.level,
                        None => known.sessions.push(session),
                    }
                }
            }
            // A partial write with no identified session cannot be compared
            // later: it would look like a takeover by the user.
            _ if written.error.is_some() && set.sessions.is_empty() => {}
            _ => {
                self.tracked.insert(app.clone(), Tracked::Applied(set));
            }
        }
    }

    /// Volume controls of `app`, found again if stale.
    fn volumes(&mut self, app: &AppId) -> Result<&[SessionVolume], ErrorCode> {
        let fresh = self
            .cache
            .as_ref()
            .is_some_and(|c| &c.app == app && c.found.elapsed() < REFRESH);
        if !fresh {
            self.cache = None;
        }
        let cached = match self.cache.take() {
            Some(cached) => cached,
            None => Cached {
                app: app.clone(),
                volumes: app_volumes(app)?,
                found: Instant::now(),
            },
        };
        Ok(&self.cache.insert(cached).volumes)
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

#[cfg(test)]
mod tests {
    use anyvox_core::ports::app_levels::SessionLevel;

    use super::*;

    fn level(session: &str, level: f32) -> SessionLevel {
        SessionLevel {
            session: session.to_owned(),
            level,
        }
    }

    fn written(sessions: Vec<SessionLevel>, error: Option<ErrorCode>) -> Written {
        Written {
            count: sessions.len(),
            sessions,
            error,
        }
    }

    #[test]
    fn once_taken_over_nothing_is_set_until_a_first_step() {
        let app = AppId::new("player");
        let mut worker = Worker::default();
        worker.tracked.insert(app.clone(), Tracked::TakenOver);
        let low = AppLevels::uniform(0.2);
        // Answered before any session is looked up: nothing is set.
        assert_eq!(worker.ramp(&app, false, &low), RampOutcome::TakenOver);
        assert_eq!(worker.ramp(&app, false, &low), RampOutcome::TakenOver);
        assert_eq!(
            worker.restore(&app, &AppLevels::uniform(0.8)),
            Ok(RestoreOutcome::KeptByUser)
        );
        assert!(worker.tracked.is_empty(), "the restore ends the lowering");
    }

    #[test]
    fn a_partial_write_keeps_what_was_really_set() {
        let app = AppId::new("player");
        let mut worker = Worker::default();
        worker.record(
            &app,
            &written(vec![level("a", 0.4), level("b", 0.2)], None),
            0.4,
        );
        // The next step reaches "a" only.
        worker.record(
            &app,
            &written(vec![level("a", 0.3)], Some(ErrorCode::AppVolumeUnavailable)),
            0.3,
        );
        let Some(Tracked::Applied(applied)) = worker.tracked.get(&app) else {
            panic!("tracked");
        };
        assert_eq!(applied.level_of("a"), 0.3);
        assert_eq!(applied.level_of("b"), 0.2, "still at the step before");
        // Read again as set: not a change by the user.
        let current = AppLevels::from_sessions(vec![level("a", 0.3), level("b", 0.2)]).unwrap();
        assert!(!worker.taken_over(&app, &current));
    }

    #[test]
    fn a_session_opened_during_the_lowering_is_watched_once_set() {
        let app = AppId::new("player");
        let mut worker = Worker::default();
        worker.record(
            &app,
            &written(vec![level("a", 0.4), level("new", 0.4)], None),
            0.4,
        );
        let moved = AppLevels::from_sessions(vec![level("a", 0.4), level("new", 0.9)]).unwrap();
        assert!(worker.taken_over(&app, &moved));
    }

    #[test]
    fn nothing_set_tracks_nothing() {
        let app = AppId::new("player");
        let mut worker = Worker::default();
        worker.record(
            &app,
            &written(Vec::new(), Some(ErrorCode::AppVolumeUnavailable)),
            0.4,
        );
        assert!(worker.tracked.is_empty());
    }
}
