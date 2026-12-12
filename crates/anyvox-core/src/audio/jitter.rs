//! Playback buffer for translated audio (pre-fill, purge, backlog).
//!
//! Translated audio arrives in bursts (blocks of about 250 ms) and is played
//! on the steady 10 ms cadence of the processing thread. The buffer:
//!
//! - waits for a pre-fill (60 ms by default) before playing, and again after
//!   it ran dry, so playback does not stutter on every packet;
//! - plays silence while waiting;
//! - holds up to 30 s; audio that does not fit is dropped and counted;
//! - reports its backlog, flagged once it exceeds 3 s;
//! - can be purged with a short fade-out (switch, renewal, language change).
//!
//! Single-threaded: owned by the processing thread. Storage is allocated
//! once, at construction; pushing and pulling never allocate.

use std::fmt;
use std::time::Duration;

use super::fade::Ramp;
use super::format::{INTERNAL_SAMPLE_RATE, duration_of, samples_in};

/// Sizes of the playback buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JitterConfig {
    /// Most audio held.
    pub capacity: Duration,
    /// Audio gathered before playback starts.
    pub prefill: Duration,
    /// Backlog beyond which the delay is reported to the user.
    pub backlog_alert: Duration,
    /// Length of the fade-out applied by [`PlaybackBuffer::purge`].
    pub purge_fade: Duration,
}

impl Default for JitterConfig {
    fn default() -> Self {
        Self {
            capacity: Duration::from_secs(30),
            prefill: Duration::from_millis(60),
            backlog_alert: Duration::from_secs(3),
            purge_fade: Duration::from_millis(10),
        }
    }
}

/// Fixed-capacity queue of translated samples at 48 kHz.
pub struct PlaybackBuffer {
    samples: Box<[f32]>,
    start: usize,
    len: usize,
    prefill: usize,
    backlog_alert: usize,
    purge_fade: usize,
    playing: bool,
    /// Samples at the head of the queue still to be faded out.
    fading: usize,
    fade: Ramp,
    overflowed: u64,
}

impl PlaybackBuffer {
    /// An empty buffer with the given sizes.
    pub fn new(config: JitterConfig) -> Self {
        let rate = INTERNAL_SAMPLE_RATE;
        let capacity = samples_in(rate, config.capacity).max(1);
        let purge_fade = samples_in(rate, config.purge_fade).max(1);
        Self {
            samples: vec![0.0; capacity].into_boxed_slice(),
            start: 0,
            len: 0,
            prefill: samples_in(rate, config.prefill).min(capacity),
            backlog_alert: samples_in(rate, config.backlog_alert),
            purge_fade,
            playing: false,
            fading: 0,
            fade: Ramp::new(1.0, purge_fade),
            overflowed: 0,
        }
    }

    /// Appends `samples`; returns how many fit. The rest is dropped and counted.
    pub fn push(&mut self, samples: &[f32]) -> usize {
        let capacity = self.samples.len();
        let taken = samples.len().min(capacity - self.len);
        let mut write = (self.start + self.len) % capacity;
        for sample in &samples[..taken] {
            self.samples[write] = *sample;
            write += 1;
            if write == capacity {
                write = 0;
            }
        }
        self.len += taken;
        self.overflowed += (samples.len() - taken) as u64;
        taken
    }

    /// Fills `out` with queued audio, then silence; returns how many queued
    /// samples were played. Plays nothing until the pre-fill is reached.
    pub fn pull(&mut self, out: &mut [f32]) -> usize {
        if !self.playing && self.len >= self.prefill.max(1) {
            self.playing = true;
        }
        let played = if self.playing {
            out.len().min(self.len)
        } else {
            0
        };
        let capacity = self.samples.len();
        for sample in &mut out[..played] {
            *sample = self.samples[self.start];
            self.start += 1;
            if self.start == capacity {
                self.start = 0;
            }
            if self.fading > 0 {
                *sample *= self.fade.next_gain();
                self.fading -= 1;
                if self.fading == 0 {
                    self.fade.jump_to(1.0);
                }
            }
        }
        self.len -= played;
        out[played..].fill(0.0);
        if self.len == 0 {
            self.playing = false;
        }
        played
    }

    /// Drops the queued audio after a short fade-out of what is about to
    /// play. Audio pushed afterwards plays normally once the fade is done.
    pub fn purge(&mut self) {
        let keep = if self.playing {
            self.len.min(self.purge_fade)
        } else {
            0
        };
        self.len = keep;
        self.fading = keep;
        if keep > 0 {
            self.fade = Ramp::new(1.0, keep);
            self.fade.set_target(0.0);
        } else {
            self.fade.jump_to(1.0);
            self.playing = false;
        }
    }

    /// Samples waiting to be played.
    pub fn queued(&self) -> usize {
        self.len
    }

    /// Duration of the audio waiting to be played.
    pub fn backlog(&self) -> Duration {
        duration_of(INTERNAL_SAMPLE_RATE, self.len)
    }

    /// Whether the backlog exceeds the alert threshold.
    pub fn is_backlogged(&self) -> bool {
        self.len > self.backlog_alert
    }

    /// Whether audio is being played (pre-fill reached and not yet run dry).
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Samples dropped so far because the buffer was full.
    pub fn overflowed(&self) -> u64 {
        self.overflowed
    }
}

impl fmt::Debug for PlaybackBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaybackBuffer")
            .field("capacity", &self.samples.len())
            .field("queued", &self.len)
            .field("playing", &self.playing)
            .field("overflowed", &self.overflowed)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> PlaybackBuffer {
        PlaybackBuffer::new(JitterConfig {
            capacity: Duration::from_millis(100),
            prefill: Duration::from_millis(10),
            backlog_alert: Duration::from_millis(50),
            purge_fade: Duration::from_millis(1),
        })
    }

    #[test]
    fn waits_for_prefill_then_plays_in_order() {
        let mut buffer = small();
        let mut out = [1.0; 480];
        buffer.push(&[0.5; 300]);
        assert_eq!(buffer.pull(&mut out), 0);
        assert!(out.iter().all(|s| *s == 0.0));
        let ramp: Vec<f32> = (0..300).map(|i| i as f32 / 1_000.0).collect();
        buffer.push(&ramp);
        assert_eq!(buffer.pull(&mut out), 480);
        assert!(out[..300].iter().all(|s| *s == 0.5));
        assert_eq!(&out[300..], &ramp[..180]);
        assert_eq!(buffer.pull(&mut out), 120);
        assert_eq!(&out[..120], &ramp[180..]);
        assert!(out[120..].iter().all(|s| *s == 0.0));
        assert!(!buffer.is_playing());
    }

    #[test]
    fn overflow_is_counted() {
        let mut buffer = small();
        assert_eq!(buffer.push(&[0.1; 6_000]), 4_800);
        assert_eq!(buffer.overflowed(), 1_200);
        assert!(buffer.is_backlogged());
        assert_eq!(buffer.backlog(), Duration::from_millis(100));
    }

    #[test]
    fn purge_fades_out_then_empties() {
        let mut buffer = small();
        buffer.push(&[1.0; 2_000]);
        let mut out = [0.0; 480];
        buffer.pull(&mut out);
        buffer.purge();
        assert_eq!(buffer.queued(), 48);
        assert_eq!(buffer.pull(&mut out), 48);
        assert!(out[..48].windows(2).all(|w| w[1] <= w[0]));
        assert!(out[0] < 1.0 && out[47] == 0.0);
        assert!(out[48..].iter().all(|s| *s == 0.0));

        buffer.push(&[0.25; 480]);
        assert_eq!(buffer.pull(&mut out), 480);
        assert!(out.iter().all(|s| *s == 0.25));
    }

    #[test]
    fn purge_before_playing_drops_everything() {
        let mut buffer = small();
        buffer.push(&[1.0; 100]);
        buffer.purge();
        assert_eq!(buffer.queued(), 0);
    }
}
