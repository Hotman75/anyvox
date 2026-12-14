//! Output routing: translation, silence or original voice, with fades.
//!
//! The router mixes the original voice and the translation with one gain
//! each. Switching route moves both gains linearly over the fade length,
//! starting from their current values, so the output never jumps, even
//! when the route changes again mid-fade. Outside a fade, the selected
//! input is copied bit for bit (or silence is written). Nothing allocates.

use std::time::Duration;

use crate::api::snapshot::OutputRoute;
use crate::audio::block::AudioBlock;
use crate::audio::fade::{DEFAULT_FADE, Ramp};

/// Gains (original, translation) for a route.
fn gains(route: OutputRoute) -> (f32, f32) {
    match route {
        OutputRoute::Original => (1.0, 0.0),
        OutputRoute::Translation => (0.0, 1.0),
        OutputRoute::Silence => (0.0, 0.0),
    }
}

/// Chooses what a direction plays out, fading between choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Router {
    route: OutputRoute,
    original: Ramp,
    translation: Ramp,
}

impl Router {
    /// A router settled on `route`, fading over `fade` on every switch.
    pub fn new(route: OutputRoute, fade: Duration) -> Self {
        let (original, translation) = gains(route);
        Self {
            route,
            original: Ramp::with_duration(original, fade),
            translation: Ramp::with_duration(translation, fade),
        }
    }

    /// Switches to `route`, fading from what is playing now.
    pub fn set_route(&mut self, route: OutputRoute) {
        self.route = route;
        let (original, translation) = gains(route);
        self.original.set_target(original);
        self.translation.set_target(translation);
    }

    /// Route selected (possibly still fading in).
    pub fn route(&self) -> OutputRoute {
        self.route
    }

    /// Gain of the original the next sample starts from.
    pub fn original_gain(&self) -> f32 {
        self.original.gain()
    }

    /// Gain of the translation the next sample starts from.
    pub fn translation_gain(&self) -> f32 {
        self.translation.gain()
    }

    /// Whether no fade is in progress.
    pub fn is_settled(&self) -> bool {
        self.original.is_settled() && self.translation.is_settled()
    }

    /// Writes the routed mix of `original` and `translation` into `out`.
    pub fn mix(&mut self, original: &AudioBlock, translation: &AudioBlock, out: &mut AudioBlock) {
        if self.is_settled() {
            match self.route {
                OutputRoute::Original => *out = *original,
                OutputRoute::Translation => *out = *translation,
                OutputRoute::Silence => *out = AudioBlock::silence(),
            }
            return;
        }
        let samples = original
            .samples()
            .iter()
            .zip(translation.samples())
            .zip(out.samples_mut());
        for ((o, t), out) in samples {
            let go = self.original.next_gain();
            let gt = self.translation.next_gain();
            *out = o * go + t * gt;
        }
    }
}

impl Default for Router {
    fn default() -> Self {
        Self::new(OutputRoute::default(), DEFAULT_FADE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::BLOCK_SAMPLES;

    fn constant(value: f32) -> AudioBlock {
        AudioBlock::from_array([value; BLOCK_SAMPLES])
    }

    #[test]
    fn settled_routes_copy_exactly() {
        let original = AudioBlock::from_array(std::array::from_fn(|i| (i as f32 * 0.1).sin()));
        let translation = constant(0.3);
        let mut out = AudioBlock::default();
        let mut router = Router::default();
        router.mix(&original, &translation, &mut out);
        assert_eq!(out, original);

        let mut router = Router::new(OutputRoute::Translation, DEFAULT_FADE);
        router.mix(&original, &translation, &mut out);
        assert_eq!(out, translation);

        let mut router = Router::new(OutputRoute::Silence, DEFAULT_FADE);
        router.mix(&original, &translation, &mut out);
        assert_eq!(out, AudioBlock::silence());
    }

    #[test]
    fn crossfade_is_monotonic_and_settles() {
        let mut router = Router::default();
        router.set_route(OutputRoute::Translation);
        let (original, translation) = (constant(1.0), constant(0.0));
        let mut out = AudioBlock::default();
        let mut all = Vec::new();
        for _ in 0..3 {
            router.mix(&original, &translation, &mut out);
            all.extend_from_slice(out.samples());
        }
        assert!(all.windows(2).all(|w| w[1] <= w[0]));
        assert!(router.is_settled());
        assert_eq!(*all.last().unwrap(), 0.0);
    }
}
