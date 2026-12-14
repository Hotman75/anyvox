//! Outbound chain: microphone to virtual microphone.
//!
//! ```text
//! micro → effects → uplink (speech gate, 48→16 kHz, chunks) → session
//!       └──────────────── original ─────────────┐
//! session → downlink (24→48 kHz, playback buffer) → router (fades) → post-effects → cable
//! ```
//!
//! One synchronous call per 10 ms block, on the processing thread's own
//! cadence; tests call it directly in virtual time. The session state
//! machine decides the [`UplinkRoute`] and the [`OutputRoute`]; the caller
//! hands translated audio to [`Outbound::push_translation`]. Writing to the
//! virtual microphone (and drift correction) belongs to the caller. Nothing
//! allocates after construction, provided the stages do not.

use std::time::Duration;

use super::chain::Chain;
use super::downlink::{Downlink, DownlinkConfig};
use super::router::Router;
use super::stage::Stage;
use super::stages::gain::Gain;
use super::uplink::{Uplink, UplinkConfig, UplinkReport, UplinkRoute};
use crate::api::snapshot::OutputRoute;
use crate::audio::block::AudioBlock;
use crate::audio::fade::DEFAULT_FADE;
use crate::audio::level::Level;
use crate::ports::translation::SessionTx;
use crate::vad::VoiceDetector;

/// Settings of the outbound chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OutboundConfig {
    /// Uplink settings.
    pub uplink: UplinkConfig,
    /// Downlink settings.
    pub downlink: DownlinkConfig,
    /// Fade length when the output route changes.
    pub route_fade: Duration,
}

impl Default for OutboundConfig {
    fn default() -> Self {
        Self {
            uplink: UplinkConfig::default(),
            downlink: DownlinkConfig::default(),
            route_fade: DEFAULT_FADE,
        }
    }
}

/// What happened during one call to [`Outbound::process`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OutboundReport {
    /// Uplink outcome (speech changes, chunks sent).
    pub uplink: UplinkReport,
    /// Level of the microphone block, before effects.
    pub input: Level,
    /// Level of the block played out.
    pub output: Level,
    /// Samples of translation taken from the playback buffer.
    pub translation_samples: usize,
    /// Peak of the translation as played (after the playback buffer's
    /// fades, the route and the gain), linear; the original voice left out.
    pub played: f32,
}

/// The whole outbound direction, block by block.
#[derive(Debug)]
pub struct Outbound {
    effects: Chain,
    post_effects: Chain,
    uplink: Uplink,
    downlink: Downlink,
    router: Router,
    processed: AudioBlock,
    translation: AudioBlock,
    /// Whether the original is never played (the inbound chain: the call
    /// application plays it itself).
    original_muted: bool,
    /// Gain applied last (unity by default, bit-exact).
    output_gain: Gain,
}

impl Outbound {
    /// An outbound chain with no effect, using `detector` for speech.
    pub fn new(detector: Box<dyn VoiceDetector>, config: OutboundConfig) -> Self {
        Self::with_effects(detector, config, Chain::new(), Chain::new())
    }

    /// An outbound chain with `effects` before translation and
    /// `post_effects` after the router (empty in v1, reserved).
    pub fn with_effects(
        detector: Box<dyn VoiceDetector>,
        config: OutboundConfig,
        effects: Chain,
        post_effects: Chain,
    ) -> Self {
        Self {
            effects,
            post_effects,
            uplink: Uplink::new(detector, config.uplink),
            downlink: Downlink::new(config.downlink),
            router: Router::new(OutputRoute::default(), config.route_fade),
            processed: AudioBlock::silence(),
            translation: AudioBlock::silence(),
            original_muted: false,
            output_gain: Gain::new(1.0),
        }
    }

    /// Never plays the original: the route "original" plays silence. Used
    /// by the inbound chain (see [`super::inbound`]).
    pub fn mute_original(&mut self) {
        self.original_muted = true;
    }

    /// Plays the original until the translation takes over, or never (the
    /// "speak" mode, the inbound chain).
    pub fn set_original_muted(&mut self, muted: bool) {
        self.original_muted = muted;
    }

    /// Whether the original is never played.
    pub fn is_original_muted(&self) -> bool {
        self.original_muted
    }

    /// Fades the gain applied to everything played to linear `gain`.
    pub fn set_output_gain(&mut self, gain: f32) {
        self.output_gain.set_gain(gain);
    }

    /// Gain applied to everything played.
    pub fn output_gain(&self) -> f32 {
        self.output_gain.gain()
    }

    /// Processes one microphone block and writes the block to play into `out`.
    pub fn process(
        &mut self,
        mic: &AudioBlock,
        route: UplinkRoute,
        tx: Option<&mut dyn SessionTx>,
        out: &mut AudioBlock,
    ) -> OutboundReport {
        let mut report = self.detect(mic);
        self.finish(&mut report, route, tx, out);
        report
    }

    /// First half of a block: effects and speech detection (see
    /// [`Uplink::analyze`]). The report carries the input level and any
    /// speech change; call [`Outbound::finish`] next with the route
    /// decided after that change.
    pub fn detect(&mut self, mic: &AudioBlock) -> OutboundReport {
        let input = Level::measure(mic.samples());
        self.processed = *mic;
        self.effects.process(&mut self.processed);
        OutboundReport {
            uplink: self.uplink.analyze(&self.processed),
            input,
            ..OutboundReport::default()
        }
    }

    /// Like [`Outbound::detect`] for a block of silence standing in for a
    /// microphone gone or silent for too long: heard as silence, so speech
    /// ends, without the detector learning anything from it.
    pub fn detect_missing(&mut self) -> OutboundReport {
        self.processed = AudioBlock::silence();
        self.effects.process(&mut self.processed);
        OutboundReport {
            uplink: self.uplink.analyze_missing(),
            ..OutboundReport::default()
        }
    }

    /// Second half of a block: sends on `route`, then mixes the
    /// translation and writes the block to play into `out`. Completes the
    /// report returned by [`Outbound::detect`].
    pub fn finish(
        &mut self,
        report: &mut OutboundReport,
        route: UplinkRoute,
        tx: Option<&mut dyn SessionTx>,
        out: &mut AudioBlock,
    ) {
        self.send(report, route, tx);
        self.play(report, out);
    }

    /// Sends held audio on `route` for 10 ms of real time (see
    /// [`Uplink::send`]), without playing anything.
    pub fn send(
        &mut self,
        report: &mut OutboundReport,
        route: UplinkRoute,
        tx: Option<&mut dyn SessionTx>,
    ) {
        self.uplink.send(route, tx, &mut report.uplink);
    }

    /// Second half of a microphone block that arrived late, once silence
    /// already stood in for it on the output: sent only (see
    /// [`Uplink::send_caught_up`]), neither mixed nor played, so the output
    /// stays in real time and the translation is not pulled twice.
    pub fn send_caught_up(
        &mut self,
        report: &mut OutboundReport,
        route: UplinkRoute,
        tx: Option<&mut dyn SessionTx>,
    ) {
        self.uplink.send_caught_up(route, tx, &mut report.uplink);
    }

    /// A block with no microphone audio, standing in for a late microphone
    /// so the output keeps its cadence: nothing is analysed (the late
    /// blocks will be, once they arrive), the original voice is silence and
    /// the translation keeps playing. Completes `report`, in which
    /// [`Outbound::send`] may have recorded what went out meanwhile.
    pub fn play_gap(&mut self, report: &mut OutboundReport, out: &mut AudioBlock) {
        self.processed = AudioBlock::silence();
        self.play(report, out);
    }

    /// Mixes the processed block with the translation into `out`.
    fn play(&mut self, report: &mut OutboundReport, out: &mut AudioBlock) {
        report.translation_samples = self.downlink.pull(&mut self.translation);
        if self.original_muted {
            self.processed = AudioBlock::silence();
        }
        let original_before = self.router.original_gain();
        let translation_before = self.router.translation_gain();
        self.router.mix(&self.processed, &self.translation, out);
        self.post_effects.process(out);
        self.output_gain.process(out);
        report.output = Level::measure(out.samples());
        let original_heard =
            !self.original_muted && (original_before > 0.0 || self.router.original_gain() > 0.0);
        report.played = if original_heard {
            // Mixed with the original voice: the translation's own share.
            let gain = translation_before.max(self.router.translation_gain());
            Level::measure(self.translation.samples()).peak * gain * self.output_gain.gain()
        } else {
            // Only the translation is played: what went out, exactly.
            report.output.peak
        };
    }

    /// Queues translated audio (PCM16 at 24 kHz); returns whether it
    /// carried sound. Blocks of zeros are never activity.
    pub fn push_translation(&mut self, pcm: &[i16]) -> bool {
        self.downlink.push(pcm)
    }

    /// Switches what is played out, with a fade.
    pub fn set_output(&mut self, route: OutputRoute) {
        self.router.set_route(route);
    }

    /// Output route selected.
    pub fn output(&self) -> OutputRoute {
        self.router.route()
    }

    /// The played translation changed session: what is queued plays on,
    /// the next sound starts a new response.
    pub fn end_translation_response(&mut self) {
        self.downlink.end_response();
    }

    /// Drops queued translation with a short fade-out.
    pub fn purge_translation(&mut self) {
        self.downlink.purge();
    }

    /// The uplink (speech state, held chunks).
    pub fn uplink(&self) -> &Uplink {
        &self.uplink
    }

    /// The uplink, for resetting it.
    pub fn uplink_mut(&mut self) -> &mut Uplink {
        &mut self.uplink
    }

    /// The downlink (playback backlog).
    pub fn downlink(&self) -> &Downlink {
        &self.downlink
    }
}
