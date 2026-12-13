//! The listened application's level over a `listen` run, against what the
//! user heard: was it lowered only while the translation played, and down
//! to the asked depth? Times are seconds from translation on; only levels
//! and counts come out.

use crate::sentences::Span;

/// Below its own level by more than this, the application is lowered
/// (the mixer's rounding and the take-over tolerance stay under it).
const LOWERED_MARGIN: f32 = 0.02;
/// Lowering may begin this long before the translated sound is loud
/// enough to count as a segment (its quiet onset is already audible to
/// the engine; the recording's clock against the mixer's).
const BEFORE_HEARD: f64 = 0.3;
/// Lowering may last this long after the translated sound ends: hold and
/// release of the ducker, plus a reading.
const AFTER_HEARD: f64 = 1.3;
/// The depth is reached this long after the translated sound starts
/// (attack and the mixer's write).
const ATTACK: f64 = 0.3;
/// Margin over the asked depth still counted as at depth.
const DEPTH_MARGIN: f32 = 0.05;

/// One reading of the application's level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Seconds from translation on.
    pub at: f64,
    /// Loudest level, if the application had a session.
    pub level: Option<f32>,
}

/// What the readings show.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelAnalysis {
    /// Readings taken before stopping.
    pub readings: usize,
    /// Lowest level read.
    pub min_level: Option<f32>,
    /// Lowest level over the application's own level.
    pub min_factor: Option<f32>,
    /// Readings lowered while no translation played (should be 0).
    pub lowered_outside: usize,
    /// Share of the readings while a translation played (after the
    /// attack) where the application was at the asked depth.
    pub at_depth_ratio: Option<f64>,
    /// Whether the last reading before stopping was lowered.
    pub lowered_at_stop: bool,
}

/// Analyses `readings` taken before `stop_at`, the application's `own`
/// level, the asked `depth` and the translated sound `heard`.
pub fn analyse(
    readings: &[Reading],
    own: f32,
    depth: f32,
    heard: &[Span],
    stop_at: f64,
) -> LevelAnalysis {
    let before: Vec<(f64, f32)> = readings
        .iter()
        .filter(|r| r.at <= stop_at)
        .filter_map(|r| r.level.map(|level| (r.at, level)))
        .collect();
    let lowered = |level: f32| level < own - LOWERED_MARGIN;
    let near_heard = |at: f64| {
        heard
            .iter()
            .any(|span| at >= span.start - BEFORE_HEARD && at <= span.end + AFTER_HEARD)
    };
    let in_depth_window = |at: f64| {
        heard
            .iter()
            .any(|span| at >= span.start + ATTACK && at <= span.end)
    };
    let min_level = before.iter().map(|(_, level)| *level).reduce(f32::min);
    let window: Vec<f32> = before
        .iter()
        .filter(|(at, _)| in_depth_window(*at))
        .map(|(_, level)| *level)
        .collect();
    let at_depth = window
        .iter()
        .filter(|level| own > 0.0 && **level / own <= depth + DEPTH_MARGIN)
        .count();
    LevelAnalysis {
        readings: before.len(),
        min_level,
        min_factor: min_level.filter(|_| own > 0.0).map(|level| level / own),
        lowered_outside: before
            .iter()
            .filter(|(at, level)| lowered(*level) && !near_heard(*at))
            .count(),
        at_depth_ratio: (!window.is_empty()).then(|| at_depth as f64 / window.len() as f64),
        lowered_at_stop: before.last().is_some_and(|(_, level)| lowered(*level)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readings(levels: &[(f64, f32)]) -> Vec<Reading> {
        levels
            .iter()
            .map(|(at, level)| Reading {
                at: *at,
                level: Some(*level),
            })
            .collect()
    }

    #[test]
    fn lowered_only_while_the_translation_plays() {
        let heard = [Span {
            start: 2.0,
            end: 4.0,
        }];
        let levels = readings(&[
            (1.0, 0.8),
            (2.1, 0.5),
            (2.5, 0.2),
            (3.5, 0.2),
            (4.5, 0.4),
            (6.0, 0.8),
        ]);
        let analysis = analyse(&levels, 0.8, 0.25, &heard, 10.0);
        assert_eq!(analysis.readings, 6);
        assert_eq!(analysis.min_level, Some(0.2));
        assert_eq!(analysis.min_factor, Some(0.25));
        assert_eq!(analysis.lowered_outside, 0);
        assert_eq!(analysis.at_depth_ratio, Some(1.0));
        assert!(!analysis.lowered_at_stop);
    }

    #[test]
    fn flags_a_lowering_without_translation_and_at_stop() {
        let heard = [Span {
            start: 2.0,
            end: 3.0,
        }];
        let levels = readings(&[(1.0, 0.5), (2.5, 0.8), (6.0, 0.3), (9.0, 0.3)]);
        let analysis = analyse(&levels, 0.8, 0.25, &heard, 7.0);
        assert_eq!(analysis.readings, 3);
        assert_eq!(analysis.lowered_outside, 2);
        assert_eq!(analysis.at_depth_ratio, Some(0.0));
        assert!(analysis.lowered_at_stop);
    }
}
