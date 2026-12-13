//! Fake application volumes: the audio sessions of each application having
//! some, with their levels, and every level written, in order. Ramp steps
//! are applied at once and compared with the levels really set, as the
//! system adapter does (once the user took the volume over, nothing is set
//! until a first step); their outcome is returned at once, or, once
//! [`FakeAppVolume::set_deferred`], only at the next step (as the adapter's
//! volume thread answers).

use std::collections::{HashMap, HashSet};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::app_levels::{AppLevels, SessionLevel};
use anyvox_core::ports::app_volume::{AppVolume, RampOutcome, RestoreOutcome};

use crate::shared::Shared;

/// Session of an application given one level only.
pub const MAIN_SESSION: &str = "main";

#[derive(Debug, Default)]
struct State {
    sessions: HashMap<AppId, Vec<SessionLevel>>,
    writes: Vec<(AppId, f32)>,
    failure: Option<ErrorCode>,
    /// Levels really set by ramp steps, per application.
    applied: HashMap<AppId, AppLevels>,
    /// Applications whose volume the user took over during the lowering.
    taken_over: HashSet<AppId>,
    /// Ramp outcomes returned one step late.
    deferred: bool,
    /// Outcome not returned yet (deferred).
    pending: Option<(AppId, RampOutcome)>,
}

impl State {
    fn current(&self, app: &AppId) -> Option<AppLevels> {
        AppLevels::from_sessions(self.sessions.get(app)?.clone())
    }

    fn write(&mut self, app: &AppId, levels: &AppLevels) -> bool {
        let Some(sessions) = self.sessions.get_mut(app) else {
            return false;
        };
        for session in sessions.iter_mut() {
            session.level = levels.level_of(&session.session).clamp(0.0, 1.0);
        }
        let loudest = sessions.iter().map(|s| s.level).fold(0.0, f32::max);
        self.writes.push((app.clone(), loudest));
        true
    }

    fn ramp_step(
        &mut self,
        app: &AppId,
        expected: Option<&AppLevels>,
        levels: &AppLevels,
    ) -> RampOutcome {
        if expected.is_none() {
            self.applied.remove(app);
            self.taken_over.remove(app);
        }
        if self.taken_over.contains(app) {
            return RampOutcome::TakenOver;
        }
        if let Some(code) = self.failure {
            return RampOutcome::Failed(code);
        }
        let Some(current) = self.current(app) else {
            return RampOutcome::NoSession;
        };
        if self
            .applied
            .get(app)
            .is_some_and(|a| current.departs_from(a))
        {
            self.applied.remove(app);
            self.taken_over.insert(app.clone());
            return RampOutcome::TakenOver;
        }
        self.write(app, levels);
        let set = AppLevels {
            fallback: levels.fallback,
            sessions: current
                .sessions
                .iter()
                .map(|s| SessionLevel {
                    session: s.session.clone(),
                    level: levels.level_of(&s.session).clamp(0.0, 1.0),
                })
                .collect(),
        };
        self.applied.insert(app.clone(), set);
        RampOutcome::Applied
    }
}

/// [`AppVolume`] in memory. Clones share the levels.
#[derive(Clone, Debug, Default)]
pub struct FakeAppVolume {
    shared: Shared<State>,
}

impl FakeAppVolume {
    /// No application has an audio session.
    pub fn new() -> Self {
        Self::default()
    }

    /// `app` has one audio session at `level` (as set by the user).
    pub fn set_level(&self, app: &AppId, level: f32) {
        self.set_sessions(app, &[(MAIN_SESSION, level)]);
    }

    /// `app` has these audio sessions, `(identifier, level)`.
    pub fn set_sessions(&self, app: &AppId, sessions: &[(&str, f32)]) {
        let sessions = sessions
            .iter()
            .map(|(id, level)| SessionLevel {
                session: (*id).to_owned(),
                level: *level,
            })
            .collect();
        self.shared.lock().sessions.insert(app.clone(), sessions);
    }

    /// `app` has no audio session any more.
    pub fn remove(&self, app: &AppId) {
        self.shared.lock().sessions.remove(app);
    }

    /// Loudest level of `app`'s sessions, if it has some.
    pub fn level(&self, app: &AppId) -> Option<f32> {
        self.shared.lock().current(app).map(|l| l.loudest())
    }

    /// Level of `app`'s session `session`.
    pub fn session_level(&self, app: &AppId, session: &str) -> Option<f32> {
        self.shared
            .lock()
            .sessions
            .get(app)?
            .iter()
            .find(|s| s.session == session)
            .map(|s| s.level)
    }

    /// Every level written so far (the loudest session), in order.
    pub fn writes(&self) -> Vec<(AppId, f32)> {
        self.shared.lock().writes.clone()
    }

    /// Makes every call fail with `code` (or work again with `None`).
    pub fn set_failure(&self, code: Option<ErrorCode>) {
        self.shared.lock().failure = code;
    }

    /// Returns each ramp step's outcome only at the next step.
    pub fn set_deferred(&self, deferred: bool) {
        self.shared.lock().deferred = deferred;
    }
}

impl AppVolume for FakeAppVolume {
    fn read(&self, app: &AppId) -> Result<Option<AppLevels>, ErrorCode> {
        let state = self.shared.lock();
        state.failure.map_or(Ok(()), Err)?;
        Ok(state.current(app))
    }

    fn write(&self, app: &AppId, levels: &AppLevels) -> Result<bool, ErrorCode> {
        let mut state = self.shared.lock();
        state.failure.map_or(Ok(()), Err)?;
        Ok(state.write(app, levels))
    }

    fn ramp(&self, app: &AppId, expected: Option<&AppLevels>, levels: &AppLevels) -> RampOutcome {
        let mut state = self.shared.lock();
        if !state.deferred {
            return state.ramp_step(app, expected, levels);
        }
        let before = match state.pending.take() {
            Some((done, before)) if done == *app => before,
            _ => RampOutcome::Pending,
        };
        if expected.is_some() && before == RampOutcome::TakenOver {
            // Known before sending: no step goes out.
            return before;
        }
        let outcome = state.ramp_step(app, expected, levels);
        state.pending = Some((app.clone(), outcome));
        if expected.is_none() {
            // A first step drops what earlier steps found.
            return RampOutcome::Pending;
        }
        before
    }

    fn restore(&self, app: &AppId, original: &AppLevels) -> Result<RestoreOutcome, ErrorCode> {
        let mut state = self.shared.lock();
        if state.pending.as_ref().is_some_and(|(done, _)| done == app) {
            state.pending = None;
        }
        let applied = state.applied.remove(app);
        let taken_over = state.taken_over.remove(app);
        state.failure.map_or(Ok(()), Err)?;
        if taken_over {
            return Ok(RestoreOutcome::KeptByUser);
        }
        Ok(match state.current(app) {
            None => RestoreOutcome::NoSession,
            Some(current) if applied.is_some_and(|a| current.departs_from(&a)) => {
                RestoreOutcome::KeptByUser
            }
            Some(_) => {
                state.write(app, original);
                RestoreOutcome::Restored
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_only_to_applications_with_a_session() {
        let volumes = FakeAppVolume::new();
        let app = AppId::new("player");
        let quarter = AppLevels::uniform(0.25);
        assert_eq!(volumes.write(&app, &quarter), Ok(false));
        volumes.set_level(&app, 1.0);
        assert_eq!(
            volumes.read(&app),
            Ok(Some(
                AppLevels::from_sessions(vec![SessionLevel {
                    session: MAIN_SESSION.to_owned(),
                    level: 1.0,
                }])
                .unwrap()
            ))
        );
        assert_eq!(volumes.write(&app, &quarter), Ok(true));
        assert_eq!(volumes.level(&app), Some(0.25));
        assert_eq!(volumes.writes(), vec![(app, 0.25)]);
    }

    #[test]
    fn a_ramp_step_yields_to_a_level_the_user_moved() {
        let volumes = FakeAppVolume::new();
        let app = AppId::new("player");
        volumes.set_level(&app, 0.8);
        let half = AppLevels::uniform(0.4);
        assert_eq!(volumes.ramp(&app, None, &half), RampOutcome::Applied);
        volumes.set_level(&app, 0.9);
        let low = AppLevels::uniform(0.2);
        assert_eq!(
            volumes.ramp(&app, Some(&half), &low),
            RampOutcome::TakenOver
        );
        assert_eq!(volumes.level(&app), Some(0.9));
        // Still the user's, even a step after: nothing is set.
        assert_eq!(volumes.ramp(&app, Some(&low), &low), RampOutcome::TakenOver);
        assert_eq!(volumes.level(&app), Some(0.9));
        assert_eq!(
            volumes.restore(&app, &AppLevels::uniform(0.8)),
            Ok(RestoreOutcome::KeptByUser)
        );
        assert_eq!(volumes.level(&app), Some(0.9));
    }

    #[test]
    fn a_failed_step_is_not_taken_for_the_user() {
        let volumes = FakeAppVolume::new();
        let app = AppId::new("player");
        volumes.set_level(&app, 0.8);
        volumes.set_deferred(true);
        let at = |level: f32| AppLevels::uniform(level);
        assert_eq!(volumes.ramp(&app, None, &at(0.7)), RampOutcome::Pending);
        volumes.set_failure(Some(ErrorCode::AppVolumeUnavailable));
        assert_eq!(
            volumes.ramp(&app, Some(&at(0.7)), &at(0.6)),
            RampOutcome::Applied
        );
        assert_eq!(
            volumes.ramp(&app, Some(&at(0.6)), &at(0.5)),
            RampOutcome::Failed(ErrorCode::AppVolumeUnavailable)
        );
        volumes.set_failure(None);
        // Still at 0.7, the last level applied: no move by the user.
        assert_eq!(
            volumes.ramp(&app, Some(&at(0.5)), &at(0.4)),
            RampOutcome::Failed(ErrorCode::AppVolumeUnavailable)
        );
        assert_eq!(
            volumes.restore(&app, &at(0.8)),
            Ok(RestoreOutcome::Restored)
        );
        assert_eq!(volumes.level(&app), Some(0.8));
    }
}
