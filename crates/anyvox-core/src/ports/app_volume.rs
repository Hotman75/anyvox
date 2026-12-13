//! Volume of an application's own sound (the "listen" mode lowers it while
//! the translation plays). Levels are the application's session volumes,
//! `0.0` to `1.0`, as set in the system volume mixer, one per session
//! ([`AppLevels`]).
//!
//! No application is named in code: the engine only passes the
//! [`AppId`] the user picked.

use crate::error::ErrorCode;
use crate::ports::app_audio::AppId;
use crate::ports::app_levels::AppLevels;

/// What is known of the ramp steps asked with [`AppVolume::ramp`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RampOutcome {
    /// Nothing new known yet (the steps are still on their way).
    Pending,
    /// The steps asked were applied.
    Applied,
    /// The application has no audio session now: nothing was set.
    NoSession,
    /// The user changed the application's volume since the last step:
    /// nothing was set, the user's levels stay.
    TakenOver,
    /// A step failed.
    Failed(ErrorCode),
}

impl RampOutcome {
    /// The outcome to report out of `self` then `next`: a move by the user
    /// first, then a failure, then a missing session.
    pub fn merge(self, next: RampOutcome) -> RampOutcome {
        fn rank(outcome: RampOutcome) -> u8 {
            match outcome {
                RampOutcome::Pending => 0,
                RampOutcome::Applied => 1,
                RampOutcome::NoSession => 2,
                RampOutcome::Failed(_) => 3,
                RampOutcome::TakenOver => 4,
            }
        }
        if rank(next) >= rank(self) { next } else { self }
    }
}

/// What [`AppVolume::restore`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreOutcome {
    /// The application's own levels were set back.
    Restored,
    /// The user changed the volume since the last ramp step actually
    /// applied: their levels stay, nothing was set.
    KeptByUser,
    /// The application has no audio session now: nothing was set.
    NoSession,
}

/// Reads and sets an application's volume.
pub trait AppVolume: Send + Sync {
    /// Current levels of `app`'s sessions, looked up afresh, or `None` when
    /// it has no audio session now. Waits for the system (briefly): the
    /// engine reads only when a lowering starts or ends.
    fn read(&self, app: &AppId) -> Result<Option<AppLevels>, ErrorCode>;

    /// Sets `app`'s sessions, looked up afresh, to `levels` (each to its
    /// own, those not listed to the fallback); `Ok(false)` when it has
    /// none now. Waits for the system: used to restore.
    fn write(&self, app: &AppId, levels: &AppLevels) -> Result<bool, ErrorCode>;

    /// One step of a ramp, without waiting: sets `app`'s sessions to
    /// `levels` unless they moved away from the levels of the last step
    /// actually applied (a step that failed does not count), which means
    /// the user changed the volume. `expected` is `None` on the first step
    /// of a lowering: the levels are set whatever they are, and what was
    /// applied before is forgotten; otherwise the levels the engine asked
    /// last (the implementation compares with what it really applied).
    /// Returns what is known of the steps asked for `app` so far, since the
    /// last call (possibly only the earlier steps' outcome).
    fn ramp(&self, app: &AppId, expected: Option<&AppLevels>, levels: &AppLevels) -> RampOutcome;

    /// Ends a lowering of `app`, waiting for the system: sets its sessions,
    /// looked up afresh, back to `original`, unless they moved away from
    /// the levels of the last ramp step actually applied (the user changed
    /// the volume: their levels stay). Without any step applied, `original`
    /// is set. Outcomes of earlier steps not yet returned by
    /// [`AppVolume::ramp`] are dropped.
    fn restore(&self, app: &AppId, original: &AppLevels) -> Result<RestoreOutcome, ErrorCode>;
}

/// No volume control on this system (or none wired): nothing is read nor
/// changed.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoAppVolume;

impl AppVolume for NoAppVolume {
    fn read(&self, _app: &AppId) -> Result<Option<AppLevels>, ErrorCode> {
        Ok(None)
    }

    fn write(&self, _app: &AppId, _levels: &AppLevels) -> Result<bool, ErrorCode> {
        Ok(false)
    }

    fn ramp(
        &self,
        _app: &AppId,
        _expected: Option<&AppLevels>,
        _levels: &AppLevels,
    ) -> RampOutcome {
        RampOutcome::NoSession
    }

    fn restore(&self, _app: &AppId, _original: &AppLevels) -> Result<RestoreOutcome, ErrorCode> {
        Ok(RestoreOutcome::NoSession)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_app_volume_changes_nothing() {
        let app = AppId::new("x");
        let levels = AppLevels::uniform(0.5);
        assert_eq!(NoAppVolume.read(&app), Ok(None));
        assert_eq!(NoAppVolume.write(&app, &levels), Ok(false));
        assert_eq!(
            NoAppVolume.ramp(&app, None, &levels),
            RampOutcome::NoSession
        );
    }

    #[test]
    fn a_move_by_the_user_outweighs_everything() {
        use RampOutcome::*;
        assert_eq!(Applied.merge(TakenOver).merge(Applied), TakenOver);
        assert_eq!(Pending.merge(Applied), Applied);
        assert_eq!(
            Failed(ErrorCode::AppVolumeUnavailable).merge(NoSession),
            Failed(ErrorCode::AppVolumeUnavailable)
        );
    }
}
