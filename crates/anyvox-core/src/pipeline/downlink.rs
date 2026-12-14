//! Path from the translation session to the playback buffer.
//!
//! Translated audio (PCM16 mono at 24 kHz) is converted to `f32`,
//! resampled to 48 kHz and queued in the [`PlaybackBuffer`]. Packets whose
//! samples all stay within the audible floor are never reported as
//! activity. Before a response, and once a response has been silent for
//! longer than the longest pause, they are the blocks of zeros the service
//! keeps sending after the end of a stream or while nothing is sent: they
//! are not queued (silence is played anyway when the buffer runs dry).
//! Pauses inside a response are queued, so the translation keeps its
//! rhythm ([`SilenceGate`]). Nothing allocates after construction.

use std::fmt;
use std::time::Duration;

use super::silence_gate::SilenceGate;
use crate::audio::block::AudioBlock;
use crate::audio::convert::pcm16_to_f32;
use crate::audio::format::{DOWNLINK_SAMPLE_RATE, samples_in};
use crate::audio::jitter::{JitterConfig, PlaybackBuffer};
use crate::audio::resample::Interpolator;

/// Samples converted per step (bounded stack scratch).
const STEP: usize = 256;

/// Settings of the downlink.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DownlinkConfig {
    /// Playback buffer sizes.
    pub jitter: JitterConfig,
    /// PCM16 magnitude at or below which a sample is silence (the session
    /// state machine's audible floor).
    pub audible_floor: i16,
    /// Longest silence kept inside a translated response; beyond it, the
    /// response is over and silent packets are dropped.
    pub pause_max: Duration,
}

impl Default for DownlinkConfig {
    fn default() -> Self {
        Self {
            jitter: JitterConfig::default(),
            audible_floor: 32,
            pause_max: Duration::from_secs(1),
        }
    }
}

/// Session audio → 48 kHz → playback buffer.
pub struct Downlink {
    interpolator: Interpolator,
    playback: PlaybackBuffer,
    audible_floor: i16,
    gate: SilenceGate,
    silent_packets: u64,
}

impl Downlink {
    /// A downlink with the given settings.
    pub fn new(config: DownlinkConfig) -> Self {
        Self {
            interpolator: Interpolator::downlink(),
            playback: PlaybackBuffer::new(config.jitter),
            audible_floor: config.audible_floor,
            gate: SilenceGate::new(samples_in(DOWNLINK_SAMPLE_RATE, config.pause_max)),
            silent_packets: 0,
        }
    }

    /// Whether `pcm` carries sound (any sample above the audible floor).
    pub fn is_audible(&self, pcm: &[i16]) -> bool {
        pcm.iter()
            .any(|s| s.unsigned_abs() > self.audible_floor.unsigned_abs())
    }

    /// Queues a packet of translated audio; returns whether it carried
    /// sound. Silent packets are queued inside a response (pauses), counted
    /// and dropped outside one.
    pub fn push(&mut self, pcm: &[i16]) -> bool {
        let audible = self.is_audible(pcm);
        if !self.gate.admit(audible, pcm.len()) {
            self.playback.set_in_response(false);
            self.silent_packets += 1;
            return false;
        }
        self.playback.set_in_response(self.gate.in_response());
        let mut float = [0.0_f32; STEP];
        let mut resampled = [0.0_f32; 2 * STEP];
        for piece in pcm.chunks(STEP) {
            let n = pcm16_to_f32(piece, &mut float);
            let m = self.interpolator.process(&float[..n], &mut resampled);
            self.playback.push_packet(&resampled[..m], audible);
        }
        audible
    }

    /// Fills `out` with the next 10 ms of translation (silence when none);
    /// returns how many samples came from the buffer.
    pub fn pull(&mut self, out: &mut AudioBlock) -> usize {
        self.playback.pull(out.samples_mut())
    }

    /// Drops queued translation after a short fade-out, and forgets the
    /// resampler's history (the next audio comes from another utterance).
    pub fn purge(&mut self) {
        self.playback.purge();
        self.playback.set_in_response(false);
        self.interpolator.reset();
        self.gate.reset();
    }

    /// Ends the current response without dropping what is queued: the
    /// translation now comes from another session (or none), so its next
    /// sound starts a new response, after the full pre-fill.
    pub fn end_response(&mut self) {
        self.gate.reset();
        self.playback.set_in_response(false);
    }

    /// The playback buffer (backlog, fill, overflow).
    pub fn playback(&self) -> &PlaybackBuffer {
        &self.playback
    }

    /// Whether a translated response is in progress (its pauses are kept).
    pub fn in_response(&self) -> bool {
        self.gate.in_response()
    }

    /// Silent packets dropped so far.
    pub fn silent_packets(&self) -> u64 {
        self.silent_packets
    }
}

impl Default for Downlink {
    fn default() -> Self {
        Self::new(DownlinkConfig::default())
    }
}

impl fmt::Debug for Downlink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Downlink")
            .field("playback", &self.playback)
            .field("silent_packets", &self.silent_packets)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_blocks_are_not_activity_and_not_queued() {
        let mut downlink = Downlink::default();
        assert!(!downlink.push(&[0; 6_000]));
        assert!(!downlink.push(&[32, -32, 0]));
        assert_eq!(downlink.playback().queued(), 0);
        assert_eq!(downlink.silent_packets(), 2);
    }

    #[test]
    fn pauses_inside_a_response_are_kept() {
        let mut downlink = Downlink::default();
        assert!(downlink.push(&[1_000; 2_400]));
        // 100 ms of pause, then speech again: all of it is queued.
        assert!(!downlink.push(&[0; 2_400]));
        assert!(downlink.push(&[1_000; 2_400]));
        assert_eq!(downlink.playback().queued(), 3 * 4_800);
        assert_eq!(downlink.silent_packets(), 0);
        assert!(downlink.in_response());
    }

    #[test]
    fn endless_zeros_after_a_response_are_dropped() {
        let mut downlink = Downlink::default();
        downlink.push(&[1_000; 2_400]);
        // 250 ms blocks of zeros: one second of them is kept as a pause.
        for _ in 0..40 {
            assert!(!downlink.push(&[0; 6_000]));
        }
        assert_eq!(downlink.playback().queued(), 4_800 + 4 * 12_000);
        assert_eq!(downlink.silent_packets(), 36);
        assert!(!downlink.in_response());
        downlink.push(&[1_000; 2_400]);
        assert!(downlink.in_response());
    }

    #[test]
    fn ending_the_response_keeps_the_queue_and_drops_the_next_zeros() {
        let mut downlink = Downlink::default();
        downlink.push(&[1_000; 2_400]);
        downlink.end_response();
        assert!(!downlink.in_response());
        assert_eq!(downlink.playback().queued(), 4_800, "nothing dropped");
        assert!(!downlink.push(&[0; 2_400]));
        assert_eq!(downlink.silent_packets(), 1);
    }

    #[test]
    fn audible_packet_doubles_in_length() {
        let mut downlink = Downlink::default();
        // 300 ms: the default pre-fill, so playback starts at once.
        assert!(downlink.push(&[1_000; 7_200]));
        assert_eq!(downlink.playback().queued(), 14_400);
        let mut block = AudioBlock::default();
        assert_eq!(downlink.pull(&mut block), 480);
    }
}
