//! Playback buffer for translated audio (pre-fill, purge, backlog).
//!
//! Translated audio arrives in bursts (blocks of about 250 ms, with network
//! jitter) and is played on the steady 10 ms cadence of the processing
//! thread. The buffer:
//!
//! - waits for a pre-fill (300 ms by default, so playback starts on the
//!   second block) before playing; a short response that never reaches it
//!   starts anyway 350 ms after its first sample arrived;
//! - after running dry inside a response, resumes once 150 ms are queued
//!   or 200 ms after audio came back, whichever comes first;
//! - fades out over the last 5 ms before running dry (only when it does run
//!   dry, in that very pull, over what is left if shorter) and fades back in
//!   over 5 ms when playback starts (over half of what is queued at most),
//!   so no hole begins or ends with a click; the two fades overlap rather
//!   than squeeze each other; no sample is skipped, none is silenced;
//! - counts no hole when what played just before running dry was silence
//!   (a pause ending a response): the next sound waits for the pre-fill;
//! - widens its thresholds by an adaptive margin when holes recur
//!   ([`super::jitter_margin`]); a hole counts only when sound comes back
//!   (blocks of zeros ending a response are not holes);
//! - plays silence while waiting;
//! - holds up to 30 s; audio that does not fit is dropped and counted;
//! - reports its backlog, flagged once it exceeds 3 s;
//! - can be purged with a short fade-out (switch, renewal, language change);
//!   audio pushed meanwhile waits for the pre-fill and fades in once the
//!   fade-out is over.
//!
//! Single-threaded: owned by the processing thread. Storage is allocated
//! once, at construction; pushing and pulling never allocate.

use std::fmt;
use std::time::Duration;

use super::fade::Ramp;
use super::format::{INTERNAL_SAMPLE_RATE, duration_of, samples_in};
use super::jitter_margin::{AdaptiveMargin, MarginConfig};
use super::playback_stats::PlaybackStats;

/// A dry spell longer than this is the end of a response, not a hole in it.
const GAP_MAX: Duration = Duration::from_secs(2);

/// Audio gathered before playback starts (two blocks of 250 ms needed).
pub const PREFILL: Duration = Duration::from_millis(300);
/// Delay after the first queued sample past which playback starts even
/// below the pre-fill (short response of a single block).
pub const START_DEADLINE: Duration = Duration::from_millis(350);
/// Audio gathered before playback resumes after running dry.
pub const RESUME_LEVEL: Duration = Duration::from_millis(150);
/// Delay after audio came back past which playback resumes even below
/// [`RESUME_LEVEL`].
pub const RESUME_WAIT: Duration = Duration::from_millis(200);
/// Length of the fades when the buffer runs dry and when playback starts.
pub const EDGE_FADE: Duration = Duration::from_millis(5);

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
    /// Playback starts this long after the first queued sample even below
    /// the pre-fill.
    pub start_deadline: Duration,
    /// Audio gathered before playback resumes after running dry.
    pub resume_level: Duration,
    /// Playback resumes this long after audio came back even below
    /// `resume_level`.
    pub resume_wait: Duration,
    /// Fade-out before running dry and fade-in at each start; zero: none.
    pub edge_fade: Duration,
    /// Adaptive margin added to the thresholds when holes recur.
    pub margin: MarginConfig,
}

impl Default for JitterConfig {
    fn default() -> Self {
        Self {
            capacity: Duration::from_secs(30),
            prefill: PREFILL,
            backlog_alert: Duration::from_secs(3),
            purge_fade: Duration::from_millis(10),
            start_deadline: START_DEADLINE,
            resume_level: RESUME_LEVEL,
            resume_wait: RESUME_WAIT,
            edge_fade: EDGE_FADE,
            margin: MarginConfig::default(),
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
    start_deadline: usize,
    resume_level: usize,
    resume_wait: usize,
    playing: bool,
    /// Samples at the head of the queue still to be faded out.
    fading: usize,
    fade: Ramp,
    /// Samples of the start and run-dry fades; zero: no such fades.
    edge_len: usize,
    /// Gain of the start and run-dry fades.
    edge: Ramp,
    /// Samples pulled while audio waited for playback to start.
    waiting: usize,
    /// The buffer ran dry while playing: the next start is a resume.
    resume: bool,
    /// Samples pulled since the buffer ran dry while playing.
    idle: usize,
    /// A purge happened since playback last started: running dry is not a
    /// hole to resume from.
    purged: bool,
    /// Samples pulled since construction (time base of the margin).
    clock: u64,
    margin: AdaptiveMargin,
    overflowed: u64,
    /// Samples of silence played since the buffer ran dry after having
    /// played; `None` before the first sound, after a purge, or once the
    /// response is over.
    dry: Option<usize>,
    /// Sound came back inside the response while the buffer was dry, after
    /// this many samples of silence: the hole is counted once playback
    /// resumes (waiting to resume does not make it too long to count).
    gap_pending: Option<usize>,
    /// Samples a dry spell may last and still be a hole.
    gap_max: usize,
    /// The buffer's push happens inside a response.
    in_response: bool,
    /// The last packet pushed carried sound.
    tail_audible: bool,
    stats: PlaybackStats,
}

impl PlaybackBuffer {
    /// An empty buffer with the given sizes.
    pub fn new(config: JitterConfig) -> Self {
        let rate = INTERNAL_SAMPLE_RATE;
        let capacity = samples_in(rate, config.capacity).max(1);
        let purge_fade = samples_in(rate, config.purge_fade).max(1);
        let prefill = samples_in(rate, config.prefill).min(capacity);
        let edge_len = samples_in(rate, config.edge_fade);
        Self {
            samples: vec![0.0; capacity].into_boxed_slice(),
            start: 0,
            len: 0,
            prefill,
            backlog_alert: samples_in(rate, config.backlog_alert),
            purge_fade,
            start_deadline: samples_in(rate, config.start_deadline),
            resume_level: samples_in(rate, config.resume_level).min(capacity),
            resume_wait: samples_in(rate, config.resume_wait),
            playing: false,
            fading: 0,
            fade: Ramp::new(1.0, purge_fade),
            edge_len,
            edge: Ramp::new(if edge_len > 0 { 0.0 } else { 1.0 }, edge_len),
            waiting: 0,
            resume: false,
            idle: 0,
            purged: false,
            clock: 0,
            margin: AdaptiveMargin::new(config.margin, prefill),
            overflowed: 0,
            dry: None,
            gap_pending: None,
            gap_max: samples_in(rate, GAP_MAX),
            in_response: false,
            tail_audible: false,
            stats: PlaybackStats::default(),
        }
    }

    /// Tells the buffer whether the audio pushed next belongs to a response
    /// in progress (to tell a hole inside it from silence between two
    /// responses). Outside a response, the next start waits for the full
    /// pre-fill again.
    pub fn set_in_response(&mut self, in_response: bool) {
        self.in_response = in_response;
        if !in_response {
            self.dry = None;
            self.gap_pending = None;
            self.resume = false;
        }
    }

    /// Holes counted so far (the stream-end fields stay zero here).
    pub fn stats(&self) -> PlaybackStats {
        self.stats
    }

    /// Appends `samples`, taken as sound; returns how many fit. The rest is
    /// dropped and counted.
    pub fn push(&mut self, samples: &[f32]) -> usize {
        self.push_packet(samples, true)
    }

    /// Appends `samples`; returns how many fit. The rest is dropped and
    /// counted. `audible`: they carry sound. Only sound coming back after
    /// the buffer ran dry inside a response makes that dry spell a hole.
    pub fn push_packet(&mut self, samples: &[f32], audible: bool) -> usize {
        if self.in_response && audible && !samples.is_empty() && self.gap_pending.is_none() {
            self.gap_pending = self.dry;
        }
        if !samples.is_empty() {
            self.tail_audible = audible;
        }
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
        let dropped = u64::try_from(samples.len() - taken).unwrap_or(u64::MAX);
        self.overflowed = self.overflowed.saturating_add(dropped);
        taken
    }

    /// Fills `out` with queued audio, then silence; returns how many queued
    /// samples were played. Plays nothing until the pre-fill is reached (or
    /// the start deadline passed).
    pub fn pull(&mut self, out: &mut [f32]) -> usize {
        self.margin.tick(self.clock);
        if !self.playing && self.len > 0 && self.ready_to_start() {
            self.begin();
        }
        if !self.playing {
            if self.len > 0 {
                self.waiting = self.waiting.saturating_add(out.len());
            } else if self.resume {
                // Silent with nothing queued; audio waiting to resume does
                // not end the response.
                self.idle = self.idle.saturating_add(out.len());
                if self.idle > self.gap_max {
                    // Silent for too long: the next sound starts afresh.
                    self.resume = false;
                }
            }
        }
        let played = match (self.playing, self.fading) {
            (false, _) => 0,
            (true, 0) => out.len().min(self.len),
            // A purge's fade-out ends playback: what was pushed after it
            // starts afresh.
            (true, fading) => out.len().min(self.len).min(fading),
        };
        let purging = self.fading > 0;
        if let Some(dry) = &mut self.dry {
            *dry = dry.saturating_add(out.len() - played);
        }
        if self.playing && self.edge_len > 0 && self.edge.target() == 0.0 && self.len > 0 {
            // Defensive: a run-dry fade never outlives its pull.
            self.retarget_edge(1.0, self.edge_len);
        }
        // The run-dry fade is applied only when the queue does run dry in
        // this pull, over its last samples (fewer if fewer are left), so
        // audio arriving before the next pull is not dipped. It overlaps
        // what remains of the fade-in: the lower of the two gains applies.
        let fade_out = if self.playing && self.edge_len > 0 && played == self.len && played > 0 {
            self.edge_len.min(played)
        } else {
            0
        };
        let fade_out_from = played - fade_out;
        let capacity = self.samples.len();
        for (index, sample) in out[..played].iter_mut().enumerate() {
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
            if self.edge_len > 0 {
                let mut gain = self.edge.next_gain();
                if index >= fade_out_from {
                    // Towards silence, one sample past the last: that last
                    // sample is still heard.
                    let left = (played - index) as f32 / (fade_out + 1) as f32;
                    gain = gain.min(left);
                }
                *sample *= gain;
            }
        }
        self.len -= played;
        out[played..].fill(0.0);
        if purging && self.fading == 0 && self.playing {
            self.end_purge(out.len() - played);
        }
        if self.len == 0 {
            if self.playing {
                // A pause ending a response, then nothing: not a hole.
                let hole = !self.purged && self.tail_audible;
                if self.dry.is_none() && hole {
                    // Ran dry after having played: silence from here on.
                    self.dry = Some(out.len() - played);
                }
                self.resume = hole;
                self.idle = out.len() - played;
                if self.edge_len > 0 {
                    // The next start fades in from silence.
                    self.edge.jump_to(0.0);
                }
            }
            self.playing = false;
            self.waiting = 0;
        }
        let pulled = u64::try_from(out.len()).unwrap_or(u64::MAX);
        self.clock = self.clock.saturating_add(pulled);
        played
    }

    /// Whether the queued audio may start playing: enough of it, or it
    /// waited long enough. The adaptive margin widens both thresholds.
    fn ready_to_start(&self) -> bool {
        let (level, wait) = if self.resume {
            (self.resume_level, self.resume_wait)
        } else {
            (self.prefill, self.start_deadline)
        };
        let extra = self.margin.extra();
        let level = level.saturating_add(extra).min(self.samples.len()).max(1);
        self.len >= level || self.waiting >= wait.saturating_add(extra)
    }

    /// Playback starts (or resumes) with a fade-in, over half of what is
    /// queued at most so that a short sound is heard, not faded away.
    fn begin(&mut self) {
        self.playing = true;
        self.waiting = 0;
        self.resume = false;
        self.purged = false;
        if self.edge_len > 0 {
            let length = self.edge_len.min((self.len / 2).max(1));
            self.retarget_edge(1.0, length);
        }
        self.close_gap();
    }

    /// Moves the edge gain from where it is to `target` over `length` samples.
    fn retarget_edge(&mut self, target: f32, length: usize) {
        self.edge = Ramp::new(self.edge.gain(), length);
        self.edge.set_target(target);
    }

    /// Playback resumes: a dry spell that sound came back from, inside the
    /// response, is a hole.
    fn close_gap(&mut self) {
        if let Some(dry) = self.dry.take()
            && self
                .gap_pending
                .is_some_and(|at_return| at_return <= self.gap_max)
        {
            let ms = duration_of(INTERNAL_SAMPLE_RATE, dry).as_millis();
            self.stats.record_gap(u64::try_from(ms).unwrap_or(u64::MAX));
            self.margin.on_gap(self.clock);
        }
        self.gap_pending = None;
    }

    /// The purge's fade-out is over with audio pushed after it still
    /// queued: playback stops, that audio waits for the pre-fill and starts
    /// with a fade-in (`silent`: samples of this pull left unplayed).
    fn end_purge(&mut self, silent: usize) {
        if self.len == 0 {
            // Nothing pushed meanwhile: running dry handles it.
            return;
        }
        self.playing = false;
        self.waiting = silent;
        if self.edge_len > 0 {
            self.edge.jump_to(0.0);
        }
    }

    /// Drops the queued audio after a short fade-out of what is about to
    /// play. Audio pushed afterwards waits for the pre-fill once the fade
    /// is done, then fades in.
    pub fn purge(&mut self) {
        self.dry = None;
        self.gap_pending = None;
        self.resume = false;
        self.waiting = 0;
        self.purged = true;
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
            if self.edge_len > 0 {
                self.edge.jump_to(0.0);
            }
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

    /// Margin currently added to the start and resume thresholds.
    pub fn margin(&self) -> Duration {
        duration_of(INTERNAL_SAMPLE_RATE, self.margin.extra())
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
#[path = "jitter_tests.rs"]
mod tests;
