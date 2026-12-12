//! Accelerated time: scenario durations divided by a constant factor.

use std::time::Duration;

/// How much faster than real time a scenario runs.
///
/// A factor of 1 000 turns the 57 min 10 s before the observed `goAway` into
/// 3.43 s. Durations reported *to* the client (such as `goAway.timeLeft`)
/// stay in scenario time; only the wall-clock waits are shortened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeScale(f64);

impl TimeScale {
    /// Real time.
    pub const REAL_TIME: Self = Self(1.0);

    /// Runs `factor` times faster than real time.
    ///
    /// # Panics
    /// If `factor` is not a finite number greater than zero.
    pub fn accelerated(factor: f64) -> Self {
        assert!(
            factor.is_finite() && factor > 0.0,
            "time scale factor must be finite and positive"
        );
        Self(factor)
    }

    /// The acceleration factor.
    pub fn factor(self) -> f64 {
        self.0
    }

    /// Wall-clock duration of a scenario duration.
    pub fn to_wall(self, scenario: Duration) -> Duration {
        Duration::from_secs_f64(scenario.as_secs_f64() / self.0)
    }
}

impl Default for TimeScale {
    fn default() -> Self {
        Self::REAL_TIME
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divides_durations() {
        let scale = TimeScale::accelerated(1000.0);
        assert_eq!(
            scale.to_wall(Duration::from_secs(3430)),
            Duration::from_millis(3430)
        );
        assert_eq!(
            TimeScale::REAL_TIME.to_wall(Duration::from_secs(2)),
            Duration::from_secs(2)
        );
    }

    #[test]
    #[should_panic(expected = "finite and positive")]
    fn rejects_zero() {
        let _ = TimeScale::accelerated(0.0);
    }
}
