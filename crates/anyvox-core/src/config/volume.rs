//! Playback volume setting.

/// Volume in percent, 0 to 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Volume(u8);

impl Volume {
    /// Full volume.
    pub const MAX: Self = Self(100);

    /// Builds a volume, clamping `percent` to 100.
    pub const fn from_percent(percent: u8) -> Self {
        Self(if percent > 100 { 100 } else { percent })
    }

    /// Volume in percent.
    pub const fn percent(self) -> u8 {
        self.0
    }

    /// Linear gain in `[0.0, 1.0]`.
    pub fn gain(self) -> f32 {
        f32::from(self.0) / 100.0
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self::MAX
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_and_converts() {
        assert_eq!(Volume::from_percent(150), Volume::MAX);
        assert_eq!(Volume::from_percent(50).gain(), 0.5);
        assert_eq!(Volume::default().percent(), 100);
    }
}
