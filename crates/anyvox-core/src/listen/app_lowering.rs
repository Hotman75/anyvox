//! Lowers the listened application while the translation plays and always
//! sets it back.
//!
//! Before a lowering starts, the application's own levels are read and
//! saved in the journal ([`VolumeRestoreStore`]); if they cannot be saved,
//! the application is not lowered at all. The entry is removed as soon as
//! the application is back at its own levels. An entry left over (crash, or
//! the application gone when restoring) is written back as soon as the
//! application has an audio session again.
//!
//! Every session keeps its own level: all are scaled by the same factor.
//! Ramp steps are asked without waiting and only when the level moves by
//! [`WRITE_STEP`] or reaches the depth, or every [`CHECK_INTERVAL`] while
//! it holds (the same level, to check it); going back to the own level
//! waits for the system. If the user changes the application's volume
//! meanwhile (seen on a ramp step or when restoring), the lowering is given up: the
//! user's level stays, the entry is removed, the capture gain goes back to
//! one, and no new lowering starts before the translation pauses.

use std::time::Duration;

use crate::error::ErrorCode;
use crate::listen::ducker::{Ducker, DuckerConfig};
use crate::ports::app_audio::AppId;
use crate::ports::app_levels::AppLevels;
use crate::ports::app_volume::{AppVolume, RampOutcome, RestoreOutcome};
use crate::ports::clock::Timestamp;
use crate::ports::volume_restore::{SavedVolume, VolumeRestoreStore};

/// Smallest factor change asked between the ends of a ramp.
pub const WRITE_STEP: f32 = 0.01;

/// While the level holds, how often it is asked again (a change by the
/// user is seen then).
pub const CHECK_INTERVAL: Duration = Duration::from_millis(250);

/// What one update did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    /// Factor of the application's own level now asked for (for the
    /// compensated gain).
    pub factor: Option<f32>,
    /// The application is no longer lowered (back at its own level, given
    /// up to the user, or another application chosen): the capture gain
    /// goes back to one.
    pub restored: bool,
    /// Error to report (each failure once until a success).
    pub error: Option<ErrorCode>,
}

/// The application being lowered and its own levels.
#[derive(Clone, Debug, PartialEq)]
struct Lowered {
    app: AppId,
    original: AppLevels,
}

/// Lowering of the listened application.
#[derive(Clone, Debug)]
pub struct AppLowering {
    ducker: Ducker,
    lowered: Option<Lowered>,
    /// Factor last asked for the lowered application (`None` after a
    /// failed step: asked again whatever the level is).
    written: Option<f32>,
    /// Factor of the last step asked in this lowering, failed or not: a
    /// step after it is never a first one (the volume side keeps comparing
    /// with what it really applied).
    asked: Option<f32>,
    /// When it was asked.
    asked_at: Option<Timestamp>,
    /// No lowering before the translation pauses (the user took the volume
    /// over, or the lowering could not start).
    yielded: bool,
    /// Last time the translation was audible.
    last_audible: Option<Timestamp>,
    /// Mirror of the journal.
    journal: Vec<SavedVolume>,
    /// The journal in memory was not saved (a save failed): saved again at
    /// the next occasion, so a stale entry is never applied later.
    unsaved: bool,
    /// The journal on disk could not be read: read again at the next
    /// occasion; meanwhile nothing is lowered and the file is never
    /// written over (it may hold levels a crash left lowered).
    unread: bool,
    last_error: Option<ErrorCode>,
}

impl AppLowering {
    /// At rest, lowering to `depth` of the own level.
    pub fn new(config: DuckerConfig, depth: f32) -> Self {
        Self {
            ducker: Ducker::new(config, depth),
            lowered: None,
            written: None,
            asked: None,
            asked_at: None,
            yielded: false,
            last_audible: None,
            journal: Vec::new(),
            unsaved: false,
            unread: false,
            last_error: None,
        }
    }

    /// Changes the depth; a lowered application ramps to it.
    pub fn set_depth(&mut self, depth: f32) {
        self.ducker.set_depth(depth);
    }

    /// Whether an application is below its own level now.
    pub fn is_lowered(&self) -> bool {
        self.lowered.is_some()
    }

    /// Levels saved and not yet restored.
    pub fn journal(&self) -> &[SavedVolume] {
        &self.journal
    }

    /// Whether something waits: a level to set back for an application not
    /// lowered now, or a journal to read or save again.
    pub fn has_pending(&self) -> bool {
        self.unsaved
            || self.unread
            || self
                .journal
                .iter()
                .any(|entry| !self.is_current(&entry.app))
    }

    /// At start: reads the journal and restores what it holds (left by a
    /// crash). If it cannot be read, it is read again later
    /// ([`AppLowering::restore_pending`], or before a lowering).
    pub fn recover(
        &mut self,
        volume: &dyn AppVolume,
        store: &dyn VolumeRestoreStore,
    ) -> Option<ErrorCode> {
        self.unread = true;
        if let Some(code) = self.load(store) {
            return Some(code);
        }
        self.restore_pending(volume, store)
    }

    /// Writes back the saved levels of applications not lowered now; those
    /// without an audio session stay in the journal. Reads the journal
    /// again if it could not be read, saves it again if a save failed.
    pub fn restore_pending(
        &mut self,
        volume: &dyn AppVolume,
        store: &dyn VolumeRestoreStore,
    ) -> Option<ErrorCode> {
        if self.unread {
            let error = self.load(store);
            if self.unread {
                return error;
            }
        }
        let mut error = None;
        let mut restored = Vec::new();
        for entry in &self.journal {
            if self.is_current(&entry.app) {
                continue;
            }
            match volume.write(&entry.app, &entry.levels) {
                Ok(true) => restored.push(entry.app.clone()),
                Ok(false) => {}
                Err(code) => error = error.or(Some(code)),
            }
        }
        let error = error.and_then(|code| self.fail(code));
        if !restored.is_empty() {
            self.journal.retain(|entry| !restored.contains(&entry.app));
            self.unsaved = true;
        }
        error.or(self.save_if_unsaved(store))
    }

    /// Advances to `now` for `app`, the translation being `audible` or
    /// not: lowers, holds or raises it.
    pub fn update(
        &mut self,
        now: Timestamp,
        app: &AppId,
        audible: bool,
        volume: &dyn AppVolume,
        store: &dyn VolumeRestoreStore,
    ) -> Step {
        let mut step = Step::default();
        if self.lowered.as_ref().is_some_and(|l| l.app != *app) {
            step.error = self.restore(volume, store);
            step.restored = true;
        }
        if audible {
            self.last_audible = Some(now);
        }
        if self.yielded {
            let paused = self
                .last_audible
                .is_none_or(|at| now.saturating_duration_since(at) >= self.ducker.hold());
            if !paused {
                return step;
            }
            self.yielded = false;
        }
        let factor = self.ducker.update(now, audible);
        if factor >= 1.0 {
            if self.lowered.is_some() {
                step.error = step.error.or(self.restore(volume, store));
                step.restored = true;
            }
            return step;
        }
        if self.lowered.is_none() && !self.start(app, volume, store, &mut step) {
            return step;
        }
        self.ramp(now, factor, volume, store, &mut step);
        step
    }

    /// Sets the application back to its own levels, waiting for the
    /// system, and forgets it (back at rest, listening stopped, mode or
    /// application changed, quitting). Levels the user changed meanwhile
    /// are kept. Without an audio session now, the levels stay in the
    /// journal, restored later.
    pub fn restore(
        &mut self,
        volume: &dyn AppVolume,
        store: &dyn VolumeRestoreStore,
    ) -> Option<ErrorCode> {
        self.ducker.reset();
        self.yielded = false;
        self.written = None;
        self.asked = None;
        let Some(lowered) = self.lowered.take() else {
            return self.save_if_unsaved(store);
        };
        // The volume side compares with the last step it really applied: a
        // step that failed (its outcome possibly not known here yet) is
        // never taken for a change by the user.
        match volume.restore(&lowered.app, &lowered.original) {
            Ok(RestoreOutcome::Restored | RestoreOutcome::KeptByUser) => {
                self.last_error = None;
                self.forget(&lowered.app, store)
            }
            Ok(RestoreOutcome::NoSession) => None,
            Err(code) => self.fail(code),
        }
    }

    /// Starts lowering `app` from rest: its own levels are those left in
    /// the journal (never restored) or those read now, saved first. Returns
    /// whether it is lowered; it is not when it plays nothing, when its
    /// levels cannot be read, or when they cannot be saved.
    fn start(
        &mut self,
        app: &AppId,
        volume: &dyn AppVolume,
        store: &dyn VolumeRestoreStore,
        step: &mut Step,
    ) -> bool {
        if self.unread {
            let error = self.load(store);
            step.error = step.error.or(error);
            if self.unread {
                self.hold_off();
                return false;
            }
        }
        let leftover = self
            .journal
            .iter()
            .find(|entry| entry.app == *app)
            .map(|entry| entry.levels.clone());
        let original = match leftover {
            Some(levels) => levels,
            None => {
                let levels = match volume.read(app) {
                    Ok(Some(levels)) if levels.loudest() > 0.0 => levels,
                    Ok(_) => {
                        self.hold_off();
                        return false;
                    }
                    Err(code) => {
                        self.hold_off();
                        step.error = step.error.or(self.fail(code));
                        return false;
                    }
                };
                self.journal.push(SavedVolume {
                    app: app.clone(),
                    levels: levels.clone(),
                });
                if let Err(code) = store.save(&self.journal) {
                    // Never lowered without its own levels on disk.
                    self.journal.pop();
                    self.hold_off();
                    step.error = step.error.or(self.fail(code));
                    return false;
                }
                self.unsaved = false;
                levels
            }
        };
        self.written = None;
        self.asked = None;
        self.asked_at = None;
        self.lowered = Some(Lowered {
            app: app.clone(),
            original,
        });
        true
    }

    /// Asks for `factor` of the own levels if it moved enough, or if the
    /// level was not checked for [`CHECK_INTERVAL`].
    fn ramp(
        &mut self,
        now: Timestamp,
        factor: f32,
        volume: &dyn AppVolume,
        store: &dyn VolumeRestoreStore,
        step: &mut Step,
    ) {
        let Some(lowered) = self.lowered.as_ref() else {
            return;
        };
        let at_depth = factor <= self.ducker.depth();
        let due = match self.written {
            None => true,
            Some(written) => {
                (written - factor).abs() >= WRITE_STEP || (at_depth && written != factor)
            }
        };
        let check = self
            .asked_at
            .is_none_or(|at| now.saturating_duration_since(at) >= CHECK_INTERVAL);
        let factor = match self.written {
            Some(written) if !due => written,
            _ => factor,
        };
        if !due && !check {
            return;
        }
        self.asked_at = Some(now);
        let levels = lowered.original.scaled(factor);
        let expected = self.asked.map(|w| lowered.original.scaled(w));
        self.asked = Some(factor);
        match volume.ramp(&lowered.app, expected.as_ref(), &levels) {
            outcome @ (RampOutcome::Applied | RampOutcome::Pending | RampOutcome::NoSession) => {
                if outcome == RampOutcome::Applied {
                    self.last_error = None;
                }
                self.written = Some(factor);
                step.factor = Some(factor);
            }
            RampOutcome::TakenOver => self.yield_to_user(store, step),
            RampOutcome::Failed(code) => {
                // Nothing known of what is set now: the next step is asked
                // whatever the factor is, still compared by the volume side
                // with the last step it really applied (a change by the
                // user meanwhile is seen).
                self.written = None;
                step.error = step.error.or(self.fail(code));
            }
        }
    }

    /// The user changed the lowered application's volume: their level
    /// stays, the lowering is given up until the translation pauses.
    fn yield_to_user(&mut self, store: &dyn VolumeRestoreStore, step: &mut Step) {
        let Some(lowered) = self.lowered.take() else {
            return;
        };
        self.written = None;
        self.asked = None;
        self.hold_off();
        step.restored = true;
        step.factor = None;
        step.error = step.error.or(self.forget(&lowered.app, store));
    }

    /// No lowering before the translation pauses.
    fn hold_off(&mut self) {
        self.ducker.reset();
        self.yielded = true;
    }

    /// Removes `app` from the journal and saves it.
    fn forget(&mut self, app: &AppId, store: &dyn VolumeRestoreStore) -> Option<ErrorCode> {
        let before = self.journal.len();
        self.journal.retain(|entry| entry.app != *app);
        if self.journal.len() != before {
            self.unsaved = true;
        }
        self.save_if_unsaved(store)
    }

    /// Reads the journal on disk, if it was not read yet, into the one in
    /// memory (an entry in memory wins: it is newer).
    fn load(&mut self, store: &dyn VolumeRestoreStore) -> Option<ErrorCode> {
        match store.load() {
            Ok(entries) => {
                self.unread = false;
                for entry in entries {
                    if !self.journal.iter().any(|known| known.app == entry.app) {
                        self.journal.push(entry);
                    }
                }
                None
            }
            Err(code) => self.fail(code),
        }
    }

    /// Saves the journal if the last save failed or it changed, never
    /// over a journal on disk not read yet.
    fn save_if_unsaved(&mut self, store: &dyn VolumeRestoreStore) -> Option<ErrorCode> {
        if !self.unsaved || self.unread {
            return None;
        }
        match store.save(&self.journal) {
            Ok(()) => {
                self.unsaved = false;
                None
            }
            Err(code) => self.fail(code),
        }
    }

    /// Whether `app` is the one lowered now.
    fn is_current(&self, app: &AppId) -> bool {
        self.lowered.as_ref().is_some_and(|l| l.app == *app)
    }

    /// `code`, unless it was the last error reported.
    fn fail(&mut self, code: ErrorCode) -> Option<ErrorCode> {
        if self.last_error == Some(code) {
            return None;
        }
        self.last_error = Some(code);
        Some(code)
    }
}

#[cfg(test)]
#[path = "app_lowering_tests.rs"]
mod tests;
