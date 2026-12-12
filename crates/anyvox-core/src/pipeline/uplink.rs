//! Path from captured audio to the translation session.
//!
//! Every 10 ms block goes through, in order:
//!
//! 1. voice activity detection ([`VoiceDetector`]);
//! 2. 48 → 16 kHz resampling and conversion to PCM16 (always, so the filter
//!    never restarts and the pre-roll is ready);
//! 3. the speech gate: audio passes while speech is detected and for the
//!    send tail after it (2 s), stretched for as long as the caller keeps
//!    the tail open ([`Uplink::keep_tail_open`]: the session state machine
//!    ends the stream once the translation is quiet); otherwise it only
//!    feeds the 500 ms pre-roll. Nothing outside speech and its tail is
//!    ever queued: a second of silence sent costs as much as a second of
//!    speech;
//! 4. on speech onset, the pre-roll is queued first, so the attack of the
//!    first word is kept;
//! 5. chunking into 100 ms chunks of 3,200 bytes; at the end of the tail
//!    the last partial chunk is padded and queued;
//! 6. the send queue (5 s, oldest dropped) holds chunks until the route
//!    allows sending; held audio then goes out in a burst limited to four
//!    times real time (accepted by the service, H4), except for the first
//!    pre-roll's worth, sent at once.
//!
//! Where audio goes is decided by the session state machine and passed in
//! as an [`UplinkRoute`]. Ending the audio stream on the session is left to
//! the caller, after the call that reports [`UplinkReport::tail_ended`].
//! Nothing allocates after construction.

use std::time::Duration;

use super::send_queue::{DEFAULT_HELD_AUDIO, SendQueue};
use crate::audio::block::AudioBlock;
use crate::audio::chunker::Chunker;
use crate::audio::convert::f32_to_pcm16;
use crate::audio::format::{
    BLOCK_DURATION, BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE, UPLINK_CHUNK_SAMPLES, UPLINK_SAMPLE_RATE,
};
use crate::audio::resample::Decimator;
use crate::ports::translation::{SendError, SessionTx};
use crate::vad::preroll::{DEFAULT_PRE_ROLL, PreRoll};
use crate::vad::{SpeechChange, VoiceDetector};

/// Uplink samples per 10 ms block (160 at 16 kHz).
const BLOCK_UPLINK_SAMPLES: usize =
    BLOCK_SAMPLES * UPLINK_SAMPLE_RATE as usize / INTERNAL_SAMPLE_RATE as usize;

/// Where speech audio goes, as decided by the session state machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UplinkRoute {
    /// Nothing is kept or sent; held audio is dropped. The pre-roll keeps
    /// running so speech can start cleanly later.
    #[default]
    Discard,
    /// Speech is held in the send queue until a session is ready.
    Hold,
    /// Held audio, then live speech, is sent to the session.
    Send,
}

/// Sizes and durations of the uplink.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UplinkConfig {
    /// Audio kept before speech onset and sent first.
    pub pre_roll: Duration,
    /// Audio keeps being sent at least this long after speech ends (the
    /// session state machine's speech tail, 2 s), longer while the tail is
    /// kept open.
    pub speech_tail: Duration,
    /// Most audio held while no session is ready.
    pub held_max: Duration,
    /// Fastest sending pace for held audio, as a multiple of real time.
    pub burst_factor: u32,
}

impl Default for UplinkConfig {
    fn default() -> Self {
        Self {
            pre_roll: DEFAULT_PRE_ROLL,
            speech_tail: Duration::from_secs(2),
            held_max: DEFAULT_HELD_AUDIO,
            burst_factor: 4,
        }
    }
}

/// What happened during one call to [`Uplink::process`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UplinkReport {
    /// Speech started or ended in this block.
    pub speech: Option<SpeechChange>,
    /// The send tail after speech ran out in this block: the last chunk is
    /// queued and the audio stream may be ended once it is sent.
    pub tail_ended: bool,
    /// Chunks handed to the session in this block.
    pub sent_chunks: usize,
    /// Why sending stopped early, if it did; unsent chunks stay queued.
    pub send_error: Option<SendError>,
}

/// Captured audio → speech gate → chunks → session.
pub struct Uplink {
    detector: Box<dyn VoiceDetector>,
    decimator: Decimator,
    pre_roll: PreRoll,
    chunker: Chunker,
    queue: SendQueue,
    speaking: bool,
    tail_blocks: u32,
    tail_left: u32,
    /// Set by the caller while the session's stream stays open: audio keeps
    /// passing the gate after speech, past the tail.
    keep_open: bool,
    /// Audio passed the gate in the last block analysed.
    passing: bool,
    /// Sending allowance, in uplink samples.
    credit: usize,
    credit_per_block: usize,
    credit_max: usize,
}

impl Uplink {
    /// An uplink using `detector` with the given sizes.
    pub fn new(detector: Box<dyn VoiceDetector>, config: UplinkConfig) -> Self {
        let pre_roll = PreRoll::new(config.pre_roll);
        let credit_max = pre_roll.capacity() + UPLINK_CHUNK_SAMPLES;
        Self {
            detector,
            decimator: Decimator::uplink(),
            chunker: Chunker::new(),
            queue: SendQueue::new(config.held_max),
            speaking: false,
            tail_blocks: (config.speech_tail.as_nanos() / BLOCK_DURATION.as_nanos()) as u32,
            tail_left: 0,
            keep_open: false,
            passing: false,
            credit: credit_max,
            credit_per_block: BLOCK_UPLINK_SAMPLES * config.burst_factor.max(1) as usize,
            credit_max,
            pre_roll,
        }
    }

    /// Processes one captured block: [`Uplink::analyze`] then
    /// [`Uplink::send`] on the same route.
    pub fn process(
        &mut self,
        block: &AudioBlock,
        route: UplinkRoute,
        tx: Option<&mut dyn SessionTx>,
    ) -> UplinkReport {
        let mut report = self.analyze(block);
        self.send(route, tx, &mut report);
        report
    }

    /// First half of a block: speech detection, resampling, speech gate,
    /// pre-roll and chunking. Nothing is sent or dropped yet, so the caller
    /// can tell the session state machine about a speech change and get
    /// the route for this very block before calling [`Uplink::send`]:
    /// the pre-roll queued on speech onset is then not discarded by a route
    /// computed before the onset.
    pub fn analyze(&mut self, block: &AudioBlock) -> UplinkReport {
        let voiced = self.detector.detect(block);
        self.gate(block, voiced)
    }

    /// Like [`Uplink::analyze`] for a block of silence standing in for
    /// audio that never came: speech moves towards its end, but the
    /// detector learns nothing from it ([`VoiceDetector::detect_missing`]).
    pub fn analyze_missing(&mut self) -> UplinkReport {
        let voiced = self.detector.detect_missing();
        self.gate(&AudioBlock::silence(), voiced)
    }

    /// Keeps the send tail open (or lets it close) from the next block
    /// analysed. While open, audio keeps passing the gate after speech, even
    /// past `speech_tail` or after the tail ran out (held audio sent late),
    /// so the session goes on receiving silence; once closed, the tail ends
    /// as usual and its last partial chunk is padded and queued. The caller
    /// keeps it open while the session state machine sends to a session,
    /// which ends the stream once the translation is quiet.
    pub fn keep_tail_open(&mut self, open: bool) {
        self.keep_open = open;
    }

    /// Resampling, speech gate, pre-roll and chunking of a block judged
    /// `voiced`.
    fn gate(&mut self, block: &AudioBlock, voiced: bool) -> UplinkReport {
        let mut report = UplinkReport::default();

        let mut resampled = [0.0_f32; BLOCK_UPLINK_SAMPLES];
        let count = self.decimator.process(block.samples(), &mut resampled);
        let mut pcm = [0_i16; BLOCK_UPLINK_SAMPLES];
        f32_to_pcm16(&resampled[..count], &mut pcm);
        let pcm = &pcm[..count];

        if voiced && !self.speaking {
            self.speaking = true;
            self.tail_left = 0;
            report.speech = Some(SpeechChange::Started);
            // Empty when speech resumes during the tail: the pre-roll is
            // only fed while nothing is being sent, so nothing is sent twice.
            let (chunker, queue) = (&mut self.chunker, &mut self.queue);
            self.pre_roll
                .drain(|samples| chunker.push(samples, |c| queue.push(c)));
        } else if !voiced && self.speaking {
            self.speaking = false;
            self.tail_left = self.tail_blocks;
            report.speech = Some(SpeechChange::Ended);
        }

        if self.is_sending() {
            if !self.passing && !self.speaking {
                // Reopened after the tail ran out: what the pre-roll holds
                // came before, not after, what is sent next.
                self.pre_roll.clear();
            }
            self.passing = true;
            let queue = &mut self.queue;
            self.chunker.push(pcm, |c| queue.push(c));
            if !self.speaking {
                self.tail_left = self.tail_left.saturating_sub(1);
                if self.tail_left == 0 && !self.keep_open {
                    self.close_tail(&mut report);
                }
            }
        } else {
            if self.passing {
                // The tail was kept open past its length, then closed.
                self.close_tail(&mut report);
            }
            self.pre_roll.push(pcm);
        }
        report
    }

    /// The send tail ends: the last partial chunk is padded and queued.
    fn close_tail(&mut self, report: &mut UplinkReport) {
        let queue = &mut self.queue;
        self.chunker.flush_padded(|c| queue.push(c));
        self.passing = false;
        report.tail_ended = true;
    }

    /// Second half of a block: sends held chunks on `route`, within the
    /// burst allowance, or drops them on [`UplinkRoute::Discard`]. Adds
    /// what was sent to `report`. Call once per 10 ms of real time, after
    /// [`Uplink::analyze`] (or alone, while the audio is late).
    ///
    /// [`UplinkRoute::Discard`] after speech also ends the send tail: no
    /// session takes it any more, and the pre-roll is fed again.
    pub fn send(
        &mut self,
        route: UplinkRoute,
        tx: Option<&mut dyn SessionTx>,
        report: &mut UplinkReport,
    ) {
        self.credit = (self.credit + self.credit_per_block).min(self.credit_max);
        self.send_held(route, tx, report);
    }

    /// Like [`Uplink::send`] for a block analysed late, whose 10 ms already
    /// went by (its [`Uplink::send`] call was made while it was missing):
    /// the burst allowance does not grow.
    pub fn send_caught_up(
        &mut self,
        route: UplinkRoute,
        tx: Option<&mut dyn SessionTx>,
        report: &mut UplinkReport,
    ) {
        self.send_held(route, tx, report);
    }

    fn send_held(
        &mut self,
        route: UplinkRoute,
        tx: Option<&mut dyn SessionTx>,
        report: &mut UplinkReport,
    ) {
        match (route, tx) {
            (UplinkRoute::Discard, _) => {
                self.queue.clear();
                if !self.speaking {
                    self.tail_left = 0;
                    self.passing = false;
                    self.chunker.clear();
                }
            }
            (UplinkRoute::Send, Some(tx)) => self.drain(tx, report),
            _ => {}
        }
    }

    /// Sends held chunks within the burst allowance.
    fn drain(&mut self, tx: &mut dyn SessionTx, report: &mut UplinkReport) {
        while self.credit >= UPLINK_CHUNK_SAMPLES {
            let Some(chunk) = self.queue.front() else {
                break;
            };
            match tx.send_audio(chunk) {
                Ok(()) => {
                    self.queue.pop();
                    self.credit -= UPLINK_CHUNK_SAMPLES;
                    report.sent_chunks += 1;
                }
                Err(error) => {
                    report.send_error = Some(error);
                    break;
                }
            }
        }
    }

    /// Whether audio currently passes the speech gate (speech, its tail,
    /// or the tail kept open).
    pub fn is_sending(&self) -> bool {
        self.speaking || self.tail_left > 0 || self.keep_open
    }

    /// Whether speech is detected now (without the tail).
    pub fn is_speaking(&self) -> bool {
        self.speaking
    }

    /// Chunks waiting to be sent.
    pub fn queued_chunks(&self) -> usize {
        self.queue.len()
    }

    /// Chunks dropped so far because the send queue was full.
    pub fn dropped_chunks(&self) -> u64 {
        self.queue.dropped()
    }

    /// How long before the block reporting [`SpeechChange::Started`] the
    /// speech is estimated to have begun (see [`VoiceDetector::onset_delay`]).
    pub fn onset_delay(&self) -> Duration {
        self.detector.onset_delay()
    }

    /// Delay added by the resampler, in 48 kHz samples.
    pub fn resampler_delay(&self) -> f32 {
        self.decimator.delay()
    }

    /// Forgets everything: detector, filter, pre-roll, partial and held chunks.
    pub fn reset(&mut self) {
        self.detector.reset();
        self.decimator.reset();
        self.pre_roll.clear();
        self.chunker.clear();
        self.queue.clear();
        self.speaking = false;
        self.tail_left = 0;
        self.keep_open = false;
        self.passing = false;
        self.credit = self.credit_max;
    }
}

impl std::fmt::Debug for Uplink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Uplink")
            .field("speaking", &self.speaking)
            .field("tail_left", &self.tail_left)
            .field("keep_open", &self.keep_open)
            .field("queued_chunks", &self.queue.len())
            .finish()
    }
}

#[cfg(test)]
#[path = "uplink_tests.rs"]
mod tests;
