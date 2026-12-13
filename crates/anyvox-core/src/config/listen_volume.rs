//! Level of the original sound in the "listen" mode: while the translation
//! plays, the listened application is lowered to this share of its own
//! level, never under [`LISTEN_VOLUME_FLOOR`].

use crate::config::volume::Volume;

/// Default level of the original while the translation plays.
pub const DEFAULT_LISTEN_VOLUME: Volume = Volume::from_percent(25);

/// Lowest level of the original, in percent: effects and music stay
/// audible.
pub const LISTEN_VOLUME_FLOOR: u8 = 5;

/// `volume` raised to the floor.
pub const fn floored(volume: Volume) -> Volume {
    if volume.percent() < LISTEN_VOLUME_FLOOR {
        Volume::from_percent(LISTEN_VOLUME_FLOOR)
    } else {
        volume
    }
}

/// Share of the application's own level kept while the translation plays,
/// in `[0.05, 1.0]`.
pub fn listen_depth(volume: Volume) -> f32 {
    floored(volume).gain()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_at_five_percent() {
        assert_eq!(floored(Volume::from_percent(0)).percent(), 5);
        assert_eq!(floored(Volume::from_percent(40)).percent(), 40);
        assert_eq!(listen_depth(Volume::from_percent(2)), 0.05);
        assert_eq!(listen_depth(DEFAULT_LISTEN_VOLUME), 0.25);
    }
}
