//! Inbound chain: call application to headphones.
//!
//! ```text
//! application → (self-echo guard, in the engine) → uplink (speech gate, 48→16 kHz, chunks) → session
//! session → downlink (24→48 kHz, playback buffer) → router (fades) → gain (translation volume) → headphones
//! ```
//!
//! The same blocks as the outbound chain ([`Outbound`]), with two
//! differences: the original is never played (the call application plays it
//! itself, so the route "original" is silence), and the translation volume
//! is applied last. The variant with a second cable (original replayed and
//! lowered) would unmute the original here; it is off.

use crate::config::volume::Volume;
use crate::pipeline::outbound::{Outbound, OutboundConfig};
use crate::vad::VoiceDetector;

/// The inbound chain, using `detector` for speech, played at `volume`.
pub fn inbound_chain(
    detector: Box<dyn VoiceDetector>,
    config: OutboundConfig,
    volume: Volume,
) -> Outbound {
    let mut chain = Outbound::new(detector, config);
    chain.mute_original();
    chain.set_output_gain(volume.gain());
    chain
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::snapshot::OutputRoute;
    use crate::audio::block::AudioBlock;
    use crate::audio::format::BLOCK_SAMPLES;
    use crate::pipeline::uplink::UplinkRoute;
    use crate::vad::energy::EnergyVad;

    fn chain(volume: Volume) -> Outbound {
        inbound_chain(
            Box::new(EnergyVad::default()),
            OutboundConfig::default(),
            volume,
        )
    }

    #[test]
    fn never_plays_the_original() {
        let mut chain = chain(Volume::MAX);
        assert_eq!(chain.output(), OutputRoute::Original);
        let loud = AudioBlock::from_array([0.5; BLOCK_SAMPLES]);
        let mut out = AudioBlock::from_array([1.0; BLOCK_SAMPLES]);
        for _ in 0..5 {
            chain.process(&loud, UplinkRoute::Discard, None, &mut out);
            assert!(out.samples().iter().all(|s| *s == 0.0));
        }
    }

    /// Peak played for a constant translation at `volume`.
    fn translation_peak(volume: Volume) -> f32 {
        let mut chain = chain(volume);
        chain.set_output(OutputRoute::Translation);
        let silence = AudioBlock::silence();
        let mut out = AudioBlock::silence();
        // Let the route fade settle.
        for _ in 0..10 {
            chain.process(&silence, UplinkRoute::Discard, None, &mut out);
        }
        // 300 ms: the default pre-fill, so playback starts at once.
        chain.push_translation(&[16_384; 7_200]);
        let mut peak = 0.0_f32;
        for _ in 0..5 {
            chain.process(&silence, UplinkRoute::Discard, None, &mut out);
            peak = out.samples().iter().fold(peak, |p, s| p.max(s.abs()));
        }
        peak
    }

    #[test]
    fn plays_the_translation_at_the_chosen_volume() {
        // The resampler rings a little on the step: compare with full volume.
        let full = translation_peak(Volume::MAX);
        let half = translation_peak(Volume::from_percent(50));
        assert!(full > 0.45, "full {full}");
        assert!((half / full - 0.5).abs() < 0.01, "half {half}, full {full}");
    }
}
