//! Levels of an application's audio sessions: an application may play
//! through several sessions (several streams, several endpoints), each with
//! its own level in the system volume mixer. Lowering scales every session
//! by the same factor, so each keeps its own level once restored.
//!
//! A session is named by an opaque identifier from the system (never shown,
//! never logged); a session not listed (it appeared later, or the system
//! gave no identifier) takes the [`AppLevels::fallback`] level.

/// Largest difference between a level read and the level last set that is
/// still ours: beyond it, the user moved the application's volume.
pub const TAKE_OVER_TOLERANCE: f32 = 0.02;

/// Level of one audio session.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionLevel {
    /// Opaque session identifier given by the system.
    pub session: String,
    /// Level, `0.0` to `1.0`.
    pub level: f32,
}

/// Levels of one application's sessions.
#[derive(Clone, Debug, PartialEq)]
pub struct AppLevels {
    /// Level of the sessions not listed in [`AppLevels::sessions`] (the
    /// loudest session when read).
    pub fallback: f32,
    /// Level of each session known, one entry per identifier.
    pub sessions: Vec<SessionLevel>,
}

impl AppLevels {
    /// Every session at `level`.
    pub fn uniform(level: f32) -> Self {
        Self {
            fallback: level.clamp(0.0, 1.0),
            sessions: Vec::new(),
        }
    }

    /// Levels of the sessions read: the fallback is the loudest one.
    /// `None` without any session.
    pub fn from_sessions(sessions: Vec<SessionLevel>) -> Option<Self> {
        let loudest = sessions.iter().map(|s| s.level).reduce(f32::max)?;
        Some(Self {
            fallback: loudest.clamp(0.0, 1.0),
            sessions,
        })
    }

    /// Level for `session`.
    pub fn level_of(&self, session: &str) -> f32 {
        self.sessions
            .iter()
            .find(|s| s.session == session)
            .map_or(self.fallback, |s| s.level)
    }

    /// Loudest level of all sessions.
    pub fn loudest(&self) -> f32 {
        self.sessions
            .iter()
            .map(|s| s.level)
            .fold(self.fallback, f32::max)
    }

    /// Every level multiplied by `factor` (clamped to `[0.0, 1.0]`).
    pub fn scaled(&self, factor: f32) -> Self {
        let scale = |level: f32| (level * factor).clamp(0.0, 1.0);
        Self {
            fallback: scale(self.fallback),
            sessions: self
                .sessions
                .iter()
                .map(|s| SessionLevel {
                    session: s.session.clone(),
                    level: scale(s.level),
                })
                .collect(),
        }
    }

    /// Whether these levels, read now, moved away from `expected` (the
    /// levels last set) by more than [`TAKE_OVER_TOLERANCE`]: the user
    /// changed the volume. Only the sessions `expected` lists are compared
    /// (all of them, at its fallback, when it lists none): a session that
    /// appeared since is not a change by the user.
    pub fn departs_from(&self, expected: &AppLevels) -> bool {
        let moved = |current: f32, wanted: f32| (current - wanted).abs() > TAKE_OVER_TOLERANCE;
        if expected.sessions.is_empty() {
            return self
                .sessions
                .iter()
                .map(|s| s.level)
                .chain(self.sessions.is_empty().then_some(self.fallback))
                .any(|level| moved(level, expected.fallback));
        }
        self.sessions.iter().any(|s| {
            expected
                .sessions
                .iter()
                .find(|e| e.session == s.session)
                .is_some_and(|e| moved(s.level, e.level))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two(a: f32, b: f32) -> AppLevels {
        AppLevels::from_sessions(vec![
            SessionLevel {
                session: "a".into(),
                level: a,
            },
            SessionLevel {
                session: "b".into(),
                level: b,
            },
        ])
        .unwrap()
    }

    #[test]
    fn each_session_keeps_its_own_level() {
        let levels = two(0.8, 0.4);
        assert_eq!(levels.fallback, 0.8);
        assert_eq!(levels.loudest(), 0.8);
        let low = levels.scaled(0.25);
        assert_eq!(low.level_of("a"), 0.2);
        assert_eq!(low.level_of("b"), 0.1);
        assert_eq!(low.level_of("new"), 0.2, "fallback for an unknown session");
        assert_eq!(AppLevels::from_sessions(Vec::new()), None);
    }

    #[test]
    fn a_move_by_the_user_is_seen_beyond_the_tolerance() {
        let expected = two(0.2, 0.1);
        assert!(!two(0.21, 0.1).departs_from(&expected));
        assert!(two(0.5, 0.1).departs_from(&expected));
        assert!(two(0.2, 0.0).departs_from(&expected));
        let mut with_new = two(0.2, 0.1);
        with_new.sessions.push(SessionLevel {
            session: "c".into(),
            level: 1.0,
        });
        assert!(
            !with_new.departs_from(&expected),
            "a new session is not a move"
        );
        assert!(AppLevels::uniform(0.5).departs_from(&AppLevels::uniform(0.2)));
        assert!(!two(0.2, 0.2).departs_from(&AppLevels::uniform(0.2)));
    }
}
