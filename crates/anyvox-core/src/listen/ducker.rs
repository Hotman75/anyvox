//! When and how far the listened application is lowered: down to the
//! chosen depth while the translation plays, over a short ramp, back up
//! once no translation was heard for [`DuckerConfig::hold`] (no pumping
//! between words), over a slower ramp.
//!
//! The level is a factor of the application's own level: `1.0` is its
//! own level, the depth is the "volume of the original" setting.

use std::time::Duration;

use crate::ports::clock::Timestamp;

/// Ramps and hold of the lowering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuckerConfig {
    /// Time to go from the own level down to the depth.
    pub attack: Duration,
    /// Time without translation before going back up.
    pub hold: Duration,
    /// Time to go from the depth back up to the own level.
    pub release: Duration,
}

impl Default for DuckerConfig {
    fn default() -> Self {
        Self {
            attack: Duration::from_millis(150),
            hold: Duration::from_millis(600),
            release: Duration::from_millis(400),
        }
    }
}

/// Factor applied to the listened application's own level.
#[derive(Clone, Debug)]
pub struct Ducker {
    config: DuckerConfig,
    depth: f32,
    factor: f32,
    /// Factor aimed at by the last update, and the factor when that aim
    /// was set: the ramp covers that way at least.
    target: f32,
    from: f32,
    last_audible: Option<Timestamp>,
    last_update: Option<Timestamp>,
}

impl Ducker {
    /// At rest (factor `1.0`), lowering to `depth` when the translation
    /// plays.
    pub fn new(config: DuckerConfig, depth: f32) -> Self {
        Self {
            config,
            depth: depth.clamp(0.0, 1.0),
            factor: 1.0,
            target: 1.0,
            from: 1.0,
            last_audible: None,
            last_update: None,
        }
    }

    /// Changes the depth; the factor ramps to it if lowered.
    pub fn set_depth(&mut self, depth: f32) {
        self.depth = depth.clamp(0.0, 1.0);
    }

    /// Advances to `now`, the translation being `audible` or not; returns
    /// the factor in effect.
    pub fn update(&mut self, now: Timestamp, audible: bool) -> f32 {
        if audible {
            self.last_audible = Some(now);
        }
        let elapsed = self
            .last_update
            .map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
        self.last_update = Some(now);
        let lowered = self
            .last_audible
            .is_some_and(|at| now.saturating_duration_since(at) < self.config.hold);
        let target = if lowered { self.depth } else { 1.0 };
        if target != self.target {
            self.target = target;
            self.from = self.factor;
        }
        // The whole way down, or more when the depth moved meanwhile (up to
        // `1.0`: nothing left to go down): a ramp always ends in its time.
        let span = (1.0 - self.depth).max((target - self.from).abs());
        if self.factor > target {
            let step = step(span, elapsed, self.config.attack);
            self.factor = (self.factor - step).max(target);
        } else if self.factor < target {
            let step = step(span, elapsed, self.config.release);
            self.factor = (self.factor + step).min(target);
        }
        self.factor
    }

    /// Time without translation before going back up.
    pub fn hold(&self) -> Duration {
        self.config.hold
    }

    /// Factor while the translation plays.
    pub fn depth(&self) -> f32 {
        self.depth
    }

    /// Factor in effect.
    pub fn factor(&self) -> f32 {
        self.factor
    }

    /// Whether the application is at its own level.
    pub fn is_resting(&self) -> bool {
        self.factor >= 1.0
    }

    /// Back to rest at once (the sound was restored).
    pub fn reset(&mut self) {
        self.factor = 1.0;
        self.target = 1.0;
        self.from = 1.0;
        self.last_audible = None;
        self.last_update = None;
    }
}

/// Share of `span` covered in `elapsed` by a ramp lasting `ramp` (all of it
/// for an instant ramp).
fn step(span: f32, elapsed: Duration, ramp: Duration) -> f32 {
    if ramp.is_zero() {
        return span.max(f32::EPSILON);
    }
    let share = elapsed.as_secs_f32() / ramp.as_secs_f32();
    span * share
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    /// Runs 10 ms steps from `from` to `to` (excluded); returns the last
    /// factor.
    fn run(ducker: &mut Ducker, from: u64, to: u64, audible: bool) -> f32 {
        let mut factor = ducker.factor();
        let mut t = from;
        while t < to {
            factor = ducker.update(at(t), audible);
            t += 10;
        }
        factor
    }

    #[test]
    fn rests_until_the_translation_plays() {
        let mut ducker = Ducker::new(DuckerConfig::default(), 0.25);
        assert_eq!(run(&mut ducker, 0, 1000, false), 1.0);
        assert!(ducker.is_resting());
    }

    #[test]
    fn ramps_down_holds_then_ramps_up() {
        let mut ducker = Ducker::new(DuckerConfig::default(), 0.25);
        ducker.update(at(0), false);
        let halfway = run(&mut ducker, 10, 80, true);
        assert!(halfway < 1.0 && halfway > 0.25, "{halfway}");
        assert_eq!(run(&mut ducker, 80, 1000, true), 0.25);
        // Short gaps between words keep it down.
        assert_eq!(run(&mut ducker, 1000, 1500, false), 0.25);
        // After the hold it goes back up over the release.
        let rising = run(&mut ducker, 1500, 1800, false);
        assert!(rising > 0.25 && rising < 1.0, "{rising}");
        assert_eq!(run(&mut ducker, 1800, 2300, false), 1.0);
        assert!(ducker.is_resting());
    }

    #[test]
    fn follows_a_new_depth_and_resets() {
        let mut ducker = Ducker::new(DuckerConfig::default(), 0.25);
        run(&mut ducker, 0, 500, true);
        ducker.set_depth(0.5);
        assert_eq!(run(&mut ducker, 500, 1000, true), 0.5);
        ducker.reset();
        assert!(ducker.is_resting());
    }

    #[test]
    fn comes_back_up_when_the_depth_is_set_to_the_own_level() {
        let mut ducker = Ducker::new(DuckerConfig::default(), 0.25);
        assert_eq!(run(&mut ducker, 0, 500, true), 0.25);
        ducker.set_depth(1.0);
        // Within the release, translation playing or not.
        assert_eq!(run(&mut ducker, 500, 920, true), 1.0);
        assert!(ducker.is_resting());
    }

    #[test]
    fn a_shallower_depth_is_reached_within_the_release() {
        let mut ducker = Ducker::new(DuckerConfig::default(), 0.0);
        assert_eq!(run(&mut ducker, 0, 500, true), 0.0);
        ducker.set_depth(0.9);
        assert_eq!(run(&mut ducker, 500, 920, true), 0.9);
    }
}
