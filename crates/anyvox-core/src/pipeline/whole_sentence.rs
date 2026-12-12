//! Whole-sentence sink of the "try my voice" mode.
//!
//! The translation of a sentence (PCM16 mono at 24 kHz) is kept in memory
//! and played, resampled to 48 kHz, only once the sentence is over: the
//! user's speech ended and no sound has come from the service, both for
//! [`WholeSentenceConfig::quiet`]. It then plays block after block, with no
//! hole, and the sink waits for the next sentence.
//!
//! - Leading silence is not stored; pauses inside the translation are, so it
//!   keeps its rhythm. Trailing silence is not played.
//! - A sentence is bounded: speech longer than
//!   [`WholeSentenceConfig::max_sentence`], or a translation filling the
//!   memory with sound, cuts it. What was received plays at once, ending with a fade
//!   ([`WholeSentenceConfig::fade`]), and the cut is reported until the
//!   next sentence starts.
//! - Without any sound [`WholeSentenceConfig::max_wait`] after the end of
//!   speech, the sentence is given up and the sink listens again.
//! - Speech during playback does not interrupt it (with loudspeakers the
//!   microphone hears the playback), and translation arriving then is
//!   ignored.
//!
//! The memory is allocated once, at construction, and nothing is ever
//! written to disk; the audio is dropped once played.

use std::fmt;
use std::time::Duration;

use crate::api::try_voice::{TryVoicePhase, TryVoiceSnapshot};
use crate::audio::block::AudioBlock;
use crate::audio::convert::i16_to_f32;
use crate::audio::format::{BLOCK_DURATION, DOWNLINK_SAMPLE_RATE, samples_in};
use crate::audio::resample::Interpolator;
use crate::ports::clock::Timestamp;
use crate::session::playback::is_audible;

/// Translated samples (24 kHz) played per 10 ms block.
const SAMPLES_PER_BLOCK: usize = samples_in(DOWNLINK_SAMPLE_RATE, BLOCK_DURATION);

/// Blocks of silence pushed through the resampler after the sentence, so
/// its filter releases the last samples.
const FLUSH_BLOCKS: u8 = 1;

/// Settings of the whole-sentence sink.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WholeSentenceConfig {
    /// The sentence is over once speech has ended and no sound has come
    /// from the service for this long (longer than the pauses kept inside a
    /// translated response).
    pub quiet: Duration,
    /// Longest sentence: speech going on past this is cut, and so is a
    /// translation longer than this (the memory holds this much audio).
    pub max_sentence: Duration,
    /// Without any translated sound this long after the end of speech, the
    /// sentence is given up.
    pub max_wait: Duration,
    /// Fade ending a cut sentence.
    pub fade: Duration,
    /// PCM16 magnitude at or below which a sample is silence.
    pub audible_floor: i16,
}

impl Default for WholeSentenceConfig {
    fn default() -> Self {
        Self {
            quiet: Duration::from_millis(1_500),
            max_sentence: Duration::from_secs(30),
            max_wait: Duration::from_secs(10),
            fade: Duration::from_millis(20),
            audible_floor: 32,
        }
    }
}

/// Keeps a sentence's translation and plays it once the sentence is over.
pub struct WholeSentence {
    config: WholeSentenceConfig,
    buffer: Vec<i16>,
    capacity: usize,
    phase: TryVoicePhase,
    too_long: bool,
    speaking: bool,
    speech_start: Option<Timestamp>,
    speech_end: Option<Timestamp>,
    /// The memory filled up and sound had to be dropped: the sentence is
    /// cut at the next block.
    full: bool,
    /// Some sound was received for this sentence.
    heard: bool,
    /// Sound arrived since the last block (dated by the next block).
    fresh: bool,
    last_sound: Option<Timestamp>,
    /// Stored samples up to the last one with sound.
    audible_end: usize,
    /// Next stored sample to play.
    cursor: usize,
    flush_left: u8,
    interpolator: Interpolator,
    scratch: [f32; SAMPLES_PER_BLOCK],
}

impl WholeSentence {
    /// A sink listening for a sentence; its memory is allocated now.
    pub fn new(config: WholeSentenceConfig) -> Self {
        let capacity = samples_in(DOWNLINK_SAMPLE_RATE, config.max_sentence);
        Self {
            config,
            buffer: Vec::with_capacity(capacity),
            capacity,
            phase: TryVoicePhase::Listening,
            too_long: false,
            speaking: false,
            speech_start: None,
            speech_end: None,
            full: false,
            heard: false,
            fresh: false,
            last_sound: None,
            audible_end: 0,
            cursor: 0,
            flush_left: 0,
            interpolator: Interpolator::downlink(),
            scratch: [0.0; SAMPLES_PER_BLOCK],
        }
    }

    /// Current state, as codes.
    pub fn snapshot(&self) -> TryVoiceSnapshot {
        TryVoiceSnapshot {
            phase: self.phase,
            too_long: self.too_long,
            max_sentence_secs: u32::try_from(self.config.max_sentence.as_secs())
                .unwrap_or(u32::MAX),
        }
    }

    /// Speech began at `at`: a new sentence when listening, the same one
    /// going on while it is translated; ignored for playback.
    pub fn speech_started(&mut self, at: Timestamp) {
        self.speaking = true;
        match self.phase {
            TryVoicePhase::Listening | TryVoicePhase::Idle => self.begin(at),
            TryVoicePhase::Translating => self.speech_end = None,
            TryVoicePhase::Playing => {}
        }
    }

    /// Speech ended at `at`.
    pub fn speech_ended(&mut self, at: Timestamp) {
        self.speaking = false;
        if self.phase == TryVoicePhase::Translating {
            self.speech_end = Some(at);
        }
    }

    /// Keeps translated audio of the current sentence; ignored when no
    /// sentence is being translated.
    pub fn push(&mut self, pcm: &[i16]) {
        if self.phase != TryVoicePhase::Translating || self.full {
            return;
        }
        let floor = self.config.audible_floor;
        if !self.heard && !is_audible(pcm, floor) {
            return;
        }
        let start = self.buffer.len();
        let take = pcm.len().min(self.capacity - start);
        self.buffer.extend_from_slice(&pcm[..take]);
        if let Some(last) = self.buffer[start..]
            .iter()
            .rposition(|s| s.unsigned_abs() > floor.unsigned_abs())
        {
            self.audible_end = start + last + 1;
            self.heard = true;
            self.fresh = true;
        }
        // Only dropped sound fills the sentence: dropped silence is not
        // missed.
        if take < pcm.len() && is_audible(&pcm[take..], floor) {
            self.full = true;
        }
    }

    /// Advances to `now` and writes the next block to play into `out`:
    /// silence unless the sentence is playing.
    pub fn next_block(&mut self, now: Timestamp, out: &mut AudioBlock) {
        if self.phase == TryVoicePhase::Translating {
            self.follow(now);
        }
        if self.phase == TryVoicePhase::Playing {
            self.play(out);
        } else {
            *out = AudioBlock::silence();
        }
    }

    fn begin(&mut self, at: Timestamp) {
        self.buffer.clear();
        self.phase = TryVoicePhase::Translating;
        self.too_long = false;
        self.speech_start = Some(at);
        self.speech_end = None;
        self.full = false;
        self.heard = false;
        self.fresh = false;
        self.last_sound = None;
        self.audible_end = 0;
    }

    /// Decides, while translating, whether the sentence is over, cut or
    /// given up.
    fn follow(&mut self, now: Timestamp) {
        if std::mem::take(&mut self.fresh) {
            self.last_sound = Some(now);
        }
        let too_long_speech = self.speaking
            && self
                .speech_start
                .is_some_and(|at| now.saturating_duration_since(at) >= self.config.max_sentence);
        if self.full || too_long_speech {
            // Nothing heard yet: nothing is cut, the sentence is dropped.
            self.too_long = self.audible_end > 0;
            self.fade_out();
            self.start_playing();
            return;
        }
        if self.speaking {
            return;
        }
        let since = |at: Option<Timestamp>| at.map(|at| now.saturating_duration_since(at));
        let quiet = |at: Option<Timestamp>| since(at).is_none_or(|d| d >= self.config.quiet);
        if self.heard {
            // Both quiet: sound received early must not start the playback
            // as soon as speech ends, before the rest of the translation.
            if quiet(self.last_sound) && quiet(self.speech_end) {
                self.start_playing();
            }
        } else if since(self.speech_end).is_some_and(|d| d >= self.config.max_wait) {
            self.listen();
        }
    }

    fn start_playing(&mut self) {
        if self.audible_end == 0 {
            self.listen();
            return;
        }
        self.phase = TryVoicePhase::Playing;
        self.cursor = 0;
        self.flush_left = FLUSH_BLOCKS;
        self.interpolator.reset();
    }

    /// Whether the sentence is being played.
    pub fn is_playing(&self) -> bool {
        self.phase == TryVoicePhase::Playing
    }

    /// Writes into `out` the next block of a sentence being played, faded
    /// to silence, and stops playing: the mode is left during playback and
    /// the sound must not stop dead. Silence when not playing.
    pub fn fade_block(&mut self, out: &mut AudioBlock) {
        if self.phase != TryVoicePhase::Playing {
            *out = AudioBlock::silence();
            return;
        }
        self.play(out);
        let samples = out.samples_mut();
        let length = samples.len() as f32;
        for (index, sample) in samples.iter_mut().enumerate() {
            *sample *= 1.0 - (index + 1) as f32 / length;
        }
        self.listen();
    }

    /// Drops the sentence and waits for the next one.
    fn listen(&mut self) {
        self.buffer.clear();
        self.audible_end = 0;
        self.cursor = 0;
        self.heard = false;
        self.phase = TryVoicePhase::Listening;
    }

    /// Fades the end of the stored sound out to silence.
    fn fade_out(&mut self) {
        let length = samples_in(DOWNLINK_SAMPLE_RATE, self.config.fade)
            .min(self.audible_end)
            .max(1);
        let start = self.audible_end.saturating_sub(length);
        for (index, sample) in self.buffer[start..self.audible_end].iter_mut().enumerate() {
            let gain = 1.0 - (index + 1) as f32 / length as f32;
            *sample = (f32::from(*sample) * gain).round() as i16;
        }
    }

    /// Writes the next 10 ms of the sentence into `out`.
    fn play(&mut self, out: &mut AudioBlock) {
        if self.cursor < self.audible_end {
            let count = SAMPLES_PER_BLOCK.min(self.audible_end - self.cursor);
            let samples = &self.buffer[self.cursor..self.cursor + count];
            for (slot, sample) in self.scratch.iter_mut().zip(samples) {
                *slot = i16_to_f32(*sample);
            }
            self.scratch[count..].fill(0.0);
            self.cursor += count;
        } else if self.flush_left > 0 {
            self.flush_left -= 1;
            self.scratch.fill(0.0);
        } else {
            self.listen();
            *out = AudioBlock::silence();
            return;
        }
        self.interpolator.process(&self.scratch, out.samples_mut());
    }
}

impl fmt::Debug for WholeSentence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WholeSentence")
            .field("phase", &self.phase)
            .field("too_long", &self.too_long)
            .field("stored", &self.buffer.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
#[path = "whole_sentence_tests.rs"]
mod tests;
