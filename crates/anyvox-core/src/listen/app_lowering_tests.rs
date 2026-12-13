use super::*;
use crate::ports::app_levels::SessionLevel;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// Sessions per application, set at once (synchronous ramp steps), and the
/// levels of the last ramp step applied to each.
#[derive(Default)]
struct Volumes(
    Mutex<HashMap<AppId, Vec<SessionLevel>>>,
    Mutex<HashMap<AppId, AppLevels>>,
);

impl Volumes {
    fn with(app: &AppId, level: f32) -> Self {
        let volumes = Self::default();
        volumes.set(app, &[("main", level)]);
        volumes
    }

    fn set(&self, app: &AppId, sessions: &[(&str, f32)]) {
        let sessions = sessions
            .iter()
            .map(|(id, level)| SessionLevel {
                session: (*id).to_owned(),
                level: *level,
            })
            .collect();
        self.0.lock().unwrap().insert(app.clone(), sessions);
    }

    fn session(&self, app: &AppId, id: &str) -> Option<f32> {
        let map = self.0.lock().unwrap();
        map.get(app)?
            .iter()
            .find(|s| s.session == id)
            .map(|s| s.level)
    }

    fn level(&self, app: &AppId) -> Option<f32> {
        self.session(app, "main")
    }

    fn current(&self, app: &AppId) -> Option<AppLevels> {
        AppLevels::from_sessions(self.0.lock().unwrap().get(app)?.clone())
    }
}

impl AppVolume for Volumes {
    fn read(&self, app: &AppId) -> Result<Option<AppLevels>, ErrorCode> {
        Ok(self.current(app))
    }

    fn write(&self, app: &AppId, levels: &AppLevels) -> Result<bool, ErrorCode> {
        let mut map = self.0.lock().unwrap();
        let Some(sessions) = map.get_mut(app) else {
            return Ok(false);
        };
        for session in sessions.iter_mut() {
            session.level = levels.level_of(&session.session);
        }
        Ok(true)
    }

    fn ramp(&self, app: &AppId, expected: Option<&AppLevels>, levels: &AppLevels) -> RampOutcome {
        let mut applied = self.1.lock().unwrap();
        if expected.is_none() {
            applied.remove(app);
        }
        match self.current(app) {
            None => RampOutcome::NoSession,
            Some(current) if applied.get(app).is_some_and(|a| current.departs_from(a)) => {
                applied.remove(app);
                RampOutcome::TakenOver
            }
            Some(_) => {
                self.write(app, levels).unwrap();
                applied.insert(app.clone(), levels.clone());
                RampOutcome::Applied
            }
        }
    }

    fn restore(&self, app: &AppId, original: &AppLevels) -> Result<RestoreOutcome, ErrorCode> {
        let applied = self.1.lock().unwrap().remove(app);
        Ok(match self.current(app) {
            None => RestoreOutcome::NoSession,
            Some(current) if applied.is_some_and(|a| current.departs_from(&a)) => {
                RestoreOutcome::KeptByUser
            }
            Some(_) => {
                self.write(app, original)?;
                RestoreOutcome::Restored
            }
        })
    }
}

#[derive(Default)]
struct Journal {
    entries: Mutex<Vec<SavedVolume>>,
    failing: Mutex<bool>,
}

impl Journal {
    fn fail(&self, failing: bool) {
        *self.failing.lock().unwrap() = failing;
    }
}

impl VolumeRestoreStore for Journal {
    fn load(&self) -> Result<Vec<SavedVolume>, ErrorCode> {
        Ok(self.entries.lock().unwrap().clone())
    }

    fn save(&self, entries: &[SavedVolume]) -> Result<(), ErrorCode> {
        if *self.failing.lock().unwrap() {
            return Err(ErrorCode::SettingsUnavailable);
        }
        *self.entries.lock().unwrap() = entries.to_vec();
        Ok(())
    }
}

fn at(ms: u64) -> Timestamp {
    Timestamp::from_origin(Duration::from_millis(ms))
}

fn saved(app: &AppId, level: f32) -> SavedVolume {
    SavedVolume {
        app: app.clone(),
        levels: AppLevels::uniform(level),
    }
}

/// Runs updates every 10 ms; returns every step.
fn run(
    lowering: &mut AppLowering,
    app: &AppId,
    (from, to): (u64, u64),
    audible: bool,
    volume: &Volumes,
    store: &Journal,
) -> Vec<Step> {
    (from..to)
        .step_by(10)
        .map(|t| lowering.update(at(t), app, audible, volume, store))
        .collect()
}

fn lowering() -> AppLowering {
    AppLowering::new(DuckerConfig::default(), 0.25)
}

#[test]
fn lowers_while_audible_and_comes_back() {
    let app = AppId::new("player");
    let volume = Volumes::with(&app, 0.8);
    let store = Journal::default();
    let mut lowering = lowering();
    run(&mut lowering, &app, (0, 500), false, &volume, &store);
    assert_eq!(volume.level(&app), Some(0.8), "untouched while silent");
    assert!(store.load().unwrap().is_empty());
    run(&mut lowering, &app, (500, 1000), true, &volume, &store);
    assert!((volume.level(&app).unwrap() - 0.2).abs() < 1e-6);
    assert_eq!(
        store.load().unwrap()[0].levels.loudest(),
        0.8,
        "saved first"
    );
    let steps = run(&mut lowering, &app, (1000, 3000), false, &volume, &store);
    assert_eq!(volume.level(&app), Some(0.8));
    assert!(!lowering.is_lowered());
    assert!(steps.iter().any(|s| s.restored));
    assert!(store.load().unwrap().is_empty(), "removed once back");
    assert!(!lowering.has_pending());
}

#[test]
fn restore_sets_the_own_level_back_at_once() {
    let app = AppId::new("player");
    let volume = Volumes::with(&app, 0.6);
    let store = Journal::default();
    let mut lowering = lowering();
    run(&mut lowering, &app, (0, 300), true, &volume, &store);
    assert!(volume.level(&app).unwrap() < 0.6);
    lowering.restore(&volume, &store);
    assert_eq!(volume.level(&app), Some(0.6));
    assert!(store.load().unwrap().is_empty());
}

#[test]
fn a_leftover_entry_is_restored_when_the_app_comes_back() {
    let app = AppId::new("player");
    let volume = Volumes::default();
    let store = Journal::default();
    store.save(&[saved(&app, 0.9)]).unwrap();
    let mut lowering = lowering();
    assert_eq!(lowering.recover(&volume, &store), None);
    assert_eq!(store.load().unwrap().len(), 1, "kept: no session");
    assert!(lowering.has_pending());
    volume.set(&app, &[("main", 0.1)]);
    lowering.restore_pending(&volume, &store);
    assert_eq!(volume.level(&app), Some(0.9));
    assert!(store.load().unwrap().is_empty());
}

#[test]
fn a_leftover_level_is_the_own_level_of_a_new_lowering() {
    let app = AppId::new("player");
    // Left lowered by a crash.
    let volume = Volumes::with(&app, 0.2);
    let store = Journal::default();
    let mut lowering = lowering();
    lowering.journal = vec![saved(&app, 0.8)];
    run(&mut lowering, &app, (0, 3000), true, &volume, &store);
    lowering.restore(&volume, &store);
    assert_eq!(volume.level(&app), Some(0.8));
}

/// An application is never lowered while its own level is not on disk: a
/// crash would leave it low with nothing to set it back.
#[test]
fn nothing_is_lowered_when_the_journal_cannot_be_saved() {
    let app = AppId::new("player");
    let volume = Volumes::with(&app, 0.8);
    let store = Journal::default();
    store.fail(true);
    let mut lowering = lowering();
    let steps = run(&mut lowering, &app, (0, 1000), true, &volume, &store);
    assert_eq!(volume.level(&app), Some(0.8));
    assert!(!lowering.is_lowered());
    assert!(lowering.journal().is_empty());
    assert!(steps.iter().all(|s| s.factor.is_none()));
    let errors: Vec<_> = steps.iter().filter_map(|s| s.error).collect();
    assert_eq!(errors, [ErrorCode::SettingsUnavailable], "reported once");
    // Saved again: the next sentence lowers it.
    store.fail(false);
    run(&mut lowering, &app, (1000, 3000), false, &volume, &store);
    run(&mut lowering, &app, (3000, 3500), true, &volume, &store);
    assert!((volume.level(&app).unwrap() - 0.2).abs() < 1e-6);
}

#[test]
fn a_volume_set_by_the_user_while_lowered_is_kept() {
    let app = AppId::new("player");
    let volume = Volumes::with(&app, 0.8);
    let store = Journal::default();
    let mut lowering = lowering();
    // Halfway down the ramp, the user sets 0.9.
    run(&mut lowering, &app, (0, 80), true, &volume, &store);
    volume.set(&app, &[("main", 0.9)]);
    let steps = run(&mut lowering, &app, (80, 600), true, &volume, &store);
    assert_eq!(volume.level(&app), Some(0.9), "their level stays");
    assert!(steps.iter().any(|s| s.restored), "gain back to one");
    assert!(!lowering.is_lowered());
    assert!(store.load().unwrap().is_empty());
    // Not lowered again before the translation pauses.
    assert!(
        steps
            .iter()
            .skip_while(|s| !s.restored)
            .all(|s| s.factor.is_none())
    );
}

#[test]
fn a_volume_set_by_the_user_at_the_depth_survives_the_restore() {
    let app = AppId::new("player");
    let volume = Volumes::with(&app, 0.8);
    let store = Journal::default();
    let mut lowering = lowering();
    run(&mut lowering, &app, (0, 500), true, &volume, &store);
    volume.set(&app, &[("main", 0.6)]);
    lowering.restore(&volume, &store);
    assert_eq!(volume.level(&app), Some(0.6));
    assert!(store.load().unwrap().is_empty());
}

#[test]
fn every_session_keeps_its_own_level() {
    let app = AppId::new("browser");
    let volume = Volumes::default();
    volume.set(&app, &[("a", 0.8), ("b", 0.4)]);
    let store = Journal::default();
    let mut lowering = lowering();
    run(&mut lowering, &app, (0, 500), true, &volume, &store);
    assert!((volume.session(&app, "a").unwrap() - 0.2).abs() < 1e-6);
    assert!((volume.session(&app, "b").unwrap() - 0.1).abs() < 1e-6);
    lowering.restore(&volume, &store);
    assert_eq!(volume.session(&app, "a"), Some(0.8));
    assert_eq!(volume.session(&app, "b"), Some(0.4));
}

#[test]
fn a_failed_save_on_restore_is_retried() {
    let app = AppId::new("player");
    let volume = Volumes::with(&app, 0.8);
    let store = Journal::default();
    let mut lowering = lowering();
    run(&mut lowering, &app, (0, 500), true, &volume, &store);
    store.fail(true);
    assert_eq!(
        lowering.restore(&volume, &store),
        Some(ErrorCode::SettingsUnavailable)
    );
    assert_eq!(store.load().unwrap().len(), 1, "stale entry on disk");
    assert!(lowering.has_pending(), "saved again later");
    store.fail(false);
    lowering.restore_pending(&volume, &store);
    assert!(store.load().unwrap().is_empty());
    assert!(!lowering.has_pending());
}

#[test]
fn another_application_is_restored_and_ungained() {
    let first = AppId::new("first");
    let second = AppId::new("second");
    let volume = Volumes::with(&first, 0.8);
    volume.set(&second, &[("main", 1.0)]);
    let store = Journal::default();
    let mut lowering = lowering();
    run(&mut lowering, &first, (0, 500), true, &volume, &store);
    let step = lowering.update(at(500), &second, true, &volume, &store);
    assert!(step.restored);
    assert_eq!(volume.level(&first), Some(0.8));
}

#[test]
fn a_volume_set_by_the_user_while_holding_is_seen_within_the_check_interval() {
    let app = AppId::new("player");
    let volume = Volumes::with(&app, 0.8);
    let store = Journal::default();
    let mut lowering = lowering();
    run(&mut lowering, &app, (0, 500), true, &volume, &store);
    assert!(lowering.is_lowered());
    volume.set(&app, &[("main", 0.6)]);
    let end = 500 + CHECK_INTERVAL.as_millis() as u64 + 20;
    let steps = run(&mut lowering, &app, (500, end), true, &volume, &store);
    assert!(steps.iter().any(|s| s.restored));
    assert!(!lowering.is_lowered());
    assert_eq!(volume.level(&app), Some(0.6));
    assert!(store.load().unwrap().is_empty());
}
