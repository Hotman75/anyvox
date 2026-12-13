//! Translated voice kept in memory for a file (the "speak" mode with the
//! file as output): nothing is written before the user picks where, so the
//! audio waits here, bounded.
//!
//! Only audible audio is kept: silence before the first sentence is
//! dropped, and silence between sentences (or inside one) is shortened to a
//! short pause, so a silent packet from the service never delays the next
//! sentence. Past the bound the recording is full: what does not fit is
//! dropped and translation is to stop.
//!
//! The samples grow in fixed chunks, never moved once written, so a long
//! recording costs no large copy in the 10 ms loop; once stopped it is
//! frozen ([`Recording::freeze`]) and lent as [`RecordedAudio`].

use std::fmt;
use std::time::Duration;

use crate::audio::format::{DOWNLINK_SAMPLE_RATE, duration_of, samples_in};
use crate::session::playback::is_audible;

/// Bound on the translated voice kept (about 173 MB as 16-bit samples).
pub const MAX_RECORDING: Duration = Duration::from_secs(60 * 60);

/// Pause kept between two sentences.
pub const SENTENCE_PAUSE: Duration = Duration::from_millis(500);

/// Duration of one chunk of samples.
const CHUNK: Duration = Duration::from_secs(10);

/// Settings of a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordingConfig {
    /// Most translated voice kept.
    pub capacity: Duration,
    /// Longest silence kept between audible audio.
    pub pause: Duration,
    /// Level (absolute 16-bit sample) above which audio is audible.
    pub audible_floor: i16,
}

impl Default for RecordingConfig {
    fn default() -> Self {
        Self {
            capacity: MAX_RECORDING,
            pause: SENTENCE_PAUSE,
            audible_floor: 32,
        }
    }
}

/// Translated voice being recorded (16-bit, mono, 24 kHz).
pub struct Recording {
    chunks: Vec<Vec<i16>>,
    len: usize,
    capacity: usize,
    pause: usize,
    chunk: usize,
    floor: i16,
    /// Silence heard since the last audible sample, not written yet.
    pending_silence: usize,
    full: bool,
}

impl Recording {
    /// An empty recording.
    pub fn new(config: RecordingConfig) -> Self {
        let capacity = samples_in(DOWNLINK_SAMPLE_RATE, config.capacity);
        Self {
            chunks: Vec::new(),
            len: 0,
            capacity,
            pause: samples_in(DOWNLINK_SAMPLE_RATE, config.pause),
            chunk: samples_in(DOWNLINK_SAMPLE_RATE, CHUNK).clamp(1, capacity.max(1)),
            floor: config.audible_floor,
            pending_silence: 0,
            full: false,
        }
    }

    /// Keeps a packet of translated audio: its audible part, after a pause
    /// no longer than the configured one.
    pub fn push(&mut self, pcm: &[i16]) {
        if self.full {
            return;
        }
        let floor = self.floor.unsigned_abs();
        let audible = |s: &i16| s.unsigned_abs() > floor;
        let (Some(first), Some(last)) =
            (pcm.iter().position(audible), pcm.iter().rposition(audible))
        else {
            self.pending_silence = self.pending_silence.saturating_add(pcm.len());
            return;
        };
        if self.len > 0 {
            let pause = self.pending_silence.saturating_add(first).min(self.pause);
            if !self.write_silence(pause) {
                self.full = true;
                return;
            }
        }
        let body = &pcm[first..=last];
        let take = body.len().min(self.capacity - self.len);
        self.write(&body[..take]);
        if take < body.len() && is_audible(&body[take..], self.floor) {
            self.full = true;
        }
        self.pending_silence = pcm.len() - last - 1;
    }

    /// Whether the bound was reached: audible audio was dropped.
    pub fn is_full(&self) -> bool {
        self.full
    }

    /// Duration recorded so far.
    pub fn duration(&self) -> Duration {
        duration_of(DOWNLINK_SAMPLE_RATE, self.len)
    }

    /// Samples recorded so far.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether nothing audible was recorded.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Stops recording: the samples, read-only.
    pub fn freeze(self) -> RecordedAudio {
        RecordedAudio {
            chunks: self.chunks,
            len: self.len,
        }
    }

    /// Writes `count` samples of silence; returns false once full.
    fn write_silence(&mut self, count: usize) -> bool {
        let count = count.min(self.capacity - self.len);
        let silence = vec![0_i16; count];
        self.write(&silence);
        self.len < self.capacity
    }

    fn write(&mut self, mut samples: &[i16]) {
        while !samples.is_empty() {
            let room = self.chunks.last().map_or(0, |c| c.capacity() - c.len());
            if room == 0 {
                self.chunks.push(Vec::with_capacity(self.chunk));
                continue;
            }
            let take = room.min(samples.len());
            if let Some(chunk) = self.chunks.last_mut() {
                chunk.extend_from_slice(&samples[..take]);
            }
            self.len += take;
            samples = &samples[take..];
        }
    }
}

impl fmt::Debug for Recording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never the audio itself.
        f.debug_struct("Recording")
            .field("len", &self.len)
            .field("full", &self.full)
            .finish_non_exhaustive()
    }
}

/// A stopped recording, lent to whoever writes it to a file (out of the
/// 10 ms loop).
#[derive(Clone, PartialEq, Eq)]
pub struct RecordedAudio {
    chunks: Vec<Vec<i16>>,
    len: usize,
}

impl RecordedAudio {
    /// Sample rate of the samples.
    pub const SAMPLE_RATE: u32 = DOWNLINK_SAMPLE_RATE;

    /// The samples, in order, chunk by chunk.
    pub fn chunks(&self) -> impl Iterator<Item = &[i16]> {
        self.chunks.iter().map(Vec::as_slice)
    }

    /// The samples in one buffer (a copy).
    pub fn to_vec(&self) -> Vec<i16> {
        let mut samples = Vec::with_capacity(self.len);
        for chunk in self.chunks() {
            samples.extend_from_slice(chunk);
        }
        samples
    }

    /// Number of samples.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there is no sample.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Duration of the recording.
    pub fn duration(&self) -> Duration {
        duration_of(DOWNLINK_SAMPLE_RATE, self.len)
    }
}

impl fmt::Debug for RecordedAudio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never the audio itself.
        f.debug_struct("RecordedAudio")
            .field("len", &self.len)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> usize {
        samples_in(DOWNLINK_SAMPLE_RATE, Duration::from_millis(n))
    }

    fn tone(len: usize) -> Vec<i16> {
        vec![1000; len]
    }

    #[test]
    fn silence_before_the_first_sentence_is_dropped() {
        let mut rec = Recording::new(RecordingConfig::default());
        rec.push(&vec![0; ms(2000)]);
        assert!(rec.is_empty());
        rec.push(&tone(ms(100)));
        assert_eq!(rec.len(), ms(100));
    }

    #[test]
    fn a_long_pause_is_shortened() {
        let mut rec = Recording::new(RecordingConfig::default());
        rec.push(&tone(ms(100)));
        for _ in 0..30 {
            rec.push(&vec![0; ms(100)]);
        }
        rec.push(&tone(ms(100)));
        assert_eq!(rec.len(), ms(100) + ms(500) + ms(100));
        let all = rec.freeze().to_vec();
        assert!(all[ms(100)..ms(600)].iter().all(|&s| s == 0));
    }

    #[test]
    fn a_silent_packet_does_not_delay_the_next_sentence() {
        let mut rec = Recording::new(RecordingConfig::default());
        rec.push(&tone(ms(100)));
        rec.push(&vec![0; ms(5000)]);
        let mut packet = vec![0; ms(200)];
        packet.extend(tone(ms(100)));
        rec.push(&packet);
        assert_eq!(rec.duration(), Duration::from_millis(700));
    }

    #[test]
    fn a_short_pause_is_kept_whole() {
        let mut rec = Recording::new(RecordingConfig::default());
        let mut packet = tone(ms(100));
        packet.extend(vec![0; ms(200)]);
        packet.extend(tone(ms(100)));
        rec.push(&packet);
        assert_eq!(rec.len(), ms(400));
    }

    #[test]
    fn memory_is_bounded_and_the_recording_fills() {
        let config = RecordingConfig {
            capacity: Duration::from_secs(1),
            ..RecordingConfig::default()
        };
        let mut rec = Recording::new(config);
        for _ in 0..9 {
            rec.push(&tone(ms(100)));
        }
        assert!(!rec.is_full());
        rec.push(&tone(ms(300)));
        assert!(rec.is_full());
        assert_eq!(rec.len(), ms(1000));
        rec.push(&tone(ms(100)));
        assert_eq!(rec.len(), ms(1000), "nothing more once full");
    }

    #[test]
    fn freezing_keeps_every_sample_in_order() {
        let config = RecordingConfig {
            capacity: Duration::from_secs(30),
            ..RecordingConfig::default()
        };
        let mut rec = Recording::new(config);
        let packet: Vec<i16> = (0..ms(1000)).map(|i| 100 + (i % 1000) as i16).collect();
        for _ in 0..25 {
            rec.push(&packet);
        }
        let frozen = rec.freeze();
        assert!(frozen.chunks().count() > 1, "spans several chunks");
        assert_eq!(frozen.len(), ms(25_000));
        assert_eq!(frozen.duration(), Duration::from_secs(25));
        let all = frozen.to_vec();
        assert_eq!(&all[..packet.len()], packet.as_slice());
        assert_eq!(&all[all.len() - packet.len()..], packet.as_slice());
    }

    #[test]
    fn debug_never_shows_the_audio() {
        let mut rec = Recording::new(RecordingConfig::default());
        rec.push(&[1234, 4321]);
        assert!(!format!("{rec:?}").contains("1234"));
        assert!(!format!("{:?}", rec.freeze()).contains("1234"));
    }
}
