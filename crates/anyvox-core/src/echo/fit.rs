//! Compares a window of blocks heard with the blocks played at one delay.
//!
//! - **Levels.** Blocks silent on both sides are left out: a shared pause
//!   (the end of a sentence, the start of the next) would otherwise make any
//!   two voices look alike. What is compared is the rise and fall of the
//!   levels while either side sounds, centred (levels are all positive, so
//!   without centring any steady sound would be "explained" by any sound
//!   played).
//! - **Brightness.** Where both sides sound and both brightnesses are
//!   known, a copy keeps the brightness played, shifted by a constant
//!   (the tilt of the call path): the log ratio must stay nearly the same.

use crate::echo::envelope::EchoEnvelope;
use crate::echo::features::BlockFeatures;

/// How well blocks heard follow the blocks played at one delay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// Share of the heard level variation left unexplained (0: a perfect
    /// copy).
    pub residual: f32,
    /// Heard level per unit of level played, over blocks audible on both
    /// sides.
    pub gain: f32,
    /// Blocks audible in what was heard.
    pub audible: usize,
    /// Mean and spread (standard deviation) of the log brightness ratio,
    /// heard over played; `None` without blocks to compare.
    pub tilt: Option<(f32, f32)>,
}

/// Fits `heard` (newest first) to `played` delayed by `half_blocks` half
/// blocks (see [`played_at`]), over the blocks where either side reaches
/// `floor`; `None` when either side has no variation to compare or they
/// move in opposite directions.
pub fn fit_at(
    heard: &[BlockFeatures],
    played: &EchoEnvelope,
    half_blocks: usize,
    floor: f32,
) -> Option<Fit> {
    let mut count = 0.0_f64;
    let (mut heard_sum, mut played_sum) = (0.0_f64, 0.0_f64);
    let (mut cross, mut energy, mut total) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut both_heard, mut both_played) = (0.0_f32, 0.0_f32);
    let (mut tilts, mut tilt_sum, mut tilt_squares) = (0.0_f32, 0.0_f32, 0.0_f32);
    let mut audible = 0;
    for (age, h) in heard.iter().enumerate() {
        let p = played_at(played, half_blocks + 2 * age);
        if h.level < floor && p.level < floor {
            continue;
        }
        let (hl, pl) = (f64::from(h.level), f64::from(p.level));
        count += 1.0;
        heard_sum += hl;
        played_sum += pl;
        cross += hl * pl;
        energy += pl * pl;
        total += hl * hl;
        if h.level >= floor {
            audible += 1;
            if p.level >= floor {
                both_heard += h.level;
                both_played += p.level;
                if let Some(tilt) = log_ratio(*h, p) {
                    tilts += 1.0;
                    tilt_sum += tilt;
                    tilt_squares += tilt * tilt;
                }
            }
        }
    }
    if count < 2.0 || both_played <= f32::EPSILON {
        return None;
    }
    // Centred sums.
    let cross = cross - heard_sum * played_sum / count;
    let energy = energy - played_sum * played_sum / count;
    let total = total - heard_sum * heard_sum / count;
    let epsilon = f64::from(f32::EPSILON);
    if energy <= epsilon || total <= epsilon || cross <= 0.0 {
        return None;
    }
    let tilt = (tilts > 0.0).then(|| {
        let mean = tilt_sum / tilts;
        (mean, (tilt_squares / tilts - mean * mean).max(0.0).sqrt())
    });
    Some(Fit {
        residual: ((total - cross * cross / energy) / total) as f32,
        gain: both_heard / both_played,
        audible,
        tilt,
    })
}

/// How closely blocks heard must follow the echo path in [`tracks`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracking {
    /// Heard level per unit of level played.
    pub gain: f32,
    /// Expected log brightness ratio (heard over played), if known.
    pub tilt: Option<f32>,
    /// Levels below this count as this.
    pub floor: f32,
    /// Largest level gap, in dB.
    pub level_db: f32,
    /// Largest gap of the log brightness ratio from the tilt.
    pub tilt_gap: f32,
}

/// Whether every block of `heard` (newest first) where either side sounds
/// follows `played` at `delay` blocks, give or take `spread` blocks: level
/// within the tolerance of the level played times the gain and, where both
/// sound, brightness within the tolerance of the tilt. Each block may
/// follow any delay of the spread, by half blocks (see [`played_at`]).
/// False if no block sounds.
pub fn tracks(
    heard: &[BlockFeatures],
    played: &EchoEnvelope,
    delay: usize,
    spread: usize,
    t: Tracking,
) -> bool {
    let mut compared = 0;
    for (age, h) in heard.iter().enumerate() {
        let low = (delay + age).saturating_sub(spread);
        let high = delay + age + spread;
        // Silent on both sides for one candidate, or followed by one.
        let mut consistent = false;
        let mut matched = false;
        for at in 2 * low..=2 * high {
            match follows(*h, played_at(played, at), t) {
                Following::Silent => consistent = true,
                Following::Yes => {
                    consistent = true;
                    matched = true;
                }
                Following::No => {}
            }
        }
        if !consistent {
            return false;
        }
        if matched {
            compared += 1;
        }
    }
    compared > 0
}

enum Following {
    /// Neither side sounds.
    Silent,
    Yes,
    No,
}

/// Whether `heard` follows the block `played` on the echo path.
fn follows(heard: BlockFeatures, played: BlockFeatures, t: Tracking) -> Following {
    let expected = t.gain * played.level;
    if heard.level < t.floor && expected < t.floor {
        return Following::Silent;
    }
    let ratio = 10.0_f32.powf(t.level_db / 20.0);
    let (level, expected) = (heard.level.max(t.floor), expected.max(t.floor));
    if level > expected * ratio || expected > level * ratio {
        return Following::No;
    }
    if let (Some(tilt), Some(found)) = (t.tilt, log_ratio(heard, played))
        && heard.level >= t.floor
        && played.level >= t.floor
        && (found - tilt).abs() > t.tilt_gap
    {
        return Following::No;
    }
    Following::Yes
}

/// The block played `half_blocks` half blocks ago: a block for an even
/// count, else the blend of the two blocks around (mean level, geometric
/// mean brightness), for a delay falling between two blocks.
pub fn played_at(played: &EchoEnvelope, half_blocks: usize) -> BlockFeatures {
    let here = played.features(half_blocks / 2);
    if half_blocks.is_multiple_of(2) {
        return here;
    }
    let next = played.features(half_blocks / 2 + 1);
    BlockFeatures {
        level: (here.level + next.level) / 2.0,
        brightness: if here.brightness > 0.0 && next.brightness > 0.0 {
            (here.brightness * next.brightness).sqrt()
        } else {
            0.0
        },
    }
}

/// Log of the brightness heard over the brightness played, when both are
/// known.
fn log_ratio(heard: BlockFeatures, played: BlockFeatures) -> Option<f32> {
    (heard.brightness > 0.0 && played.brightness > 0.0)
        .then(|| (heard.brightness / played.brightness).ln())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLOOR: f32 = 0.003;

    fn block(level: f32, brightness: f32) -> BlockFeatures {
        BlockFeatures { level, brightness }
    }

    fn levels(levels: &[f32]) -> Vec<BlockFeatures> {
        levels
            .iter()
            .map(|l| BlockFeatures::level_only(*l))
            .collect()
    }

    fn envelope(blocks: &[BlockFeatures]) -> EchoEnvelope {
        let mut played = EchoEnvelope::new(FLOOR);
        for b in blocks {
            played.push_features(*b);
        }
        played
    }

    fn tracking(gain: f32, tilt: Option<f32>, level_db: f32) -> Tracking {
        Tracking {
            gain,
            tilt,
            floor: FLOOR,
            level_db,
            tilt_gap: 0.1,
        }
    }

    #[test]
    fn a_scaled_copy_fits_perfectly_with_its_gain() {
        // Played oldest first; heard is the same, newest first, at half level.
        let played = envelope(&levels(&[0.1, 0.4, 0.2, 0.0, 0.3]));
        let heard = levels(&[0.15, 0.0, 0.1, 0.2, 0.05]);
        let fit = fit_at(&heard, &played, 0, FLOOR).expect("fit");
        assert!(fit.residual < 1e-5, "{fit:?}");
        assert!((fit.gain - 0.5).abs() < 1e-5, "{fit:?}");
        assert_eq!(fit.audible, 4);
        assert_eq!(fit.tilt, None);
        assert!(tracks(&heard, &played, 0, 0, tracking(0.5, None, 1.0)));
        assert!(!tracks(&heard, &played, 0, 0, tracking(1.0, None, 3.0)));
    }

    #[test]
    fn brightness_must_keep_a_constant_tilt() {
        let played = envelope(&[block(0.1, 0.02), block(0.4, 0.03), block(0.2, 0.04)]);
        // Same levels; brightness doubled (a constant tilt), newest first.
        let copy = [block(0.2, 0.08), block(0.4, 0.06), block(0.1, 0.04)];
        let fit = fit_at(&copy, &played, 0, FLOOR).expect("fit");
        let (tilt, spread) = fit.tilt.expect("tilt");
        assert!(
            (tilt - 2.0_f32.ln()).abs() < 1e-4 && spread < 1e-3,
            "{fit:?}"
        );
        assert!(tracks(&copy, &played, 0, 0, tracking(1.0, Some(tilt), 1.0)));
        // Same levels, another voice: the brightness moves on its own.
        let other = [block(0.2, 0.02), block(0.4, 0.06), block(0.1, 0.04)];
        let (_, spread) = fit_at(&other, &played, 0, FLOOR)
            .and_then(|f| f.tilt)
            .expect("tilt");
        assert!(spread > 0.3);
        assert!(!tracks(
            &other,
            &played,
            0,
            0,
            tracking(1.0, Some(tilt), 1.0)
        ));
    }

    #[test]
    fn shared_silence_does_not_make_voices_alike() {
        // Both silent, then both sounding with unrelated shapes.
        let played = envelope(&levels(&[0.1, 0.4, 0.1, 0.4, 0.0, 0.0, 0.0, 0.0]));
        let heard = levels(&[0.0, 0.0, 0.0, 0.0, 0.3, 0.3, 0.1, 0.1]);
        let fit = fit_at(&heard, &played, 0, FLOOR);
        assert!(fit.is_none_or(|f| f.residual > 0.5), "{fit:?}");
    }

    #[test]
    fn steady_levels_have_nothing_to_compare() {
        let played = envelope(&levels(&[0.1, 0.4, 0.2, 0.05, 0.3]));
        assert_eq!(fit_at(&levels(&[0.2; 5]), &played, 0, FLOOR), None);
        let steady = envelope(&levels(&[0.2; 5]));
        let varied = levels(&[0.1, 0.4, 0.2, 0.05, 0.3]);
        assert_eq!(fit_at(&varied, &steady, 0, FLOOR), None);
    }

    #[test]
    fn opposite_movements_do_not_fit() {
        let played = envelope(&levels(&[0.1, 0.4, 0.1, 0.4]));
        assert_eq!(
            fit_at(&levels(&[0.1, 0.4, 0.1, 0.4]), &played, 0, FLOOR),
            None
        );
    }

    #[test]
    fn sound_where_nothing_was_played_is_not_tracked() {
        let played = envelope(&levels(&[0.0, 0.0]));
        let t = tracking(1.0, None, 6.0);
        assert!(!tracks(&levels(&[0.2, 0.2]), &played, 0, 0, t));
        assert!(!tracks(&levels(&[0.0, 0.0]), &played, 0, 0, t));
    }
}
