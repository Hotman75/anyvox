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
//!    feeds the 800 ms pre-roll. With [`SendGating::Speech`] (the default)
//!    nothing outside speech and its tail is ever queued: a second of
//!    silence sent costs as much as a second of speech. With
//!    [`SendGating::Continuous`] ([`Uplink::set_gating`]) every block
//!    passes while the route holds or sends;
//! 4. on speech onset, the pre-roll is queued first, so the attack of the
//!    first word is kept;
//! 5. chunking into 100 ms chunks of 3,200 bytes; at the end of the tail
//!    the last partial chunk is padded and queued;
//! 6. the send queue ([`UplinkConfig::held_max`], oldest dropped) holds chunks until the route
//!    allows sending; held audio then goes out in a burst limited to four
//!    times real time by default (accepted by the service, H4;
//!    [`Uplink::set_burst_factor`]), except for the first pre-roll's
//!    worth, sent at once. Audio coming in lumps goes out evenly instead
//!    with [`Uplink::set_steady`] ([`SendPace`]).
//!
//! The peaks of the audio actually sent are kept per block of capture, for
//! the sound traces ([`Uplink::take_sent`]).
//!
//! Where audio goes is decided by the session state machine and passed in
//! as an [`UplinkRoute`]. Ending the audio stream on the session is left to
//! the caller, after the call that reports [`UplinkReport::tail_ended`].
//! Nothing allocates after construction.

use std::time::Duration;

pub use super::send_gating::SendGating;
use super::send_pace::SendPace;
use super::send_queue::{ChunkSpan, DEFAULT_HELD_AUDIO, SendQueue};
use super::sent_levels::SentLevels;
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
pub(super) const BLOCK_UPLINK_SAMPLES: usize =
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

/// Default [`UplinkConfig::burst_factor`]: held audio goes out at four
/// times real time at most.
pub const DEFAULT_BURST_FACTOR: u32 = 4;

impl Default for UplinkConfig {
    fn default() -> Self {
        Self {
            pre_roll: DEFAULT_PRE_ROLL,
            speech_tail: Duration::from_secs(2),
            held_max: DEFAULT_HELD_AUDIO,
            burst_factor: DEFAULT_BURST_FACTOR,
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
    /// Speech only, or every block.
    gating: SendGating,
    /// The last route was [`UplinkRoute::Discard`] (or none was given
    /// yet): no session takes the audio, the continuous gate stays closed.
    discarding: bool,
    /// Audio passed the gate in the last block analysed.
    passing: bool,
    /// The last block analysed, if it passed the gate without speech (and
    /// so not through the pre-roll): a discard decided for that very block
    /// gives it back to the pre-roll, so the audio just before the next
    /// speech is not one block short. Forgotten once a send or hold is
    /// decided for it.
    last_passed: Option<([i16; BLOCK_UPLINK_SAMPLES], usize)>,
    /// How fast held chunks may go out.
    pace: SendPace,
    /// Uplink samples analysed so far (never reset): where each sample was
    /// captured.
    position: u64,
    /// Uplink position of the chunker's first pending sample.
    pending_at: u64,
    /// Peaks of the audio sent, until taken.
    sent: SentLevels,
}

/// Feeds `samples`, captured from uplink position `at`, to the chunker;
/// completed chunks are queued with where they were captured.
fn feed(
    chunker: &mut Chunker,
    queue: &mut SendQueue,
    pending_at: &mut u64,
    samples: &[i16],
    at: u64,
) {
    if chunker.pending() == 0 {
        *pending_at = at;
    }
    let mut start = *pending_at;
    chunker.push(samples, |chunk| {
        let span = ChunkSpan {
            start,
            len: UPLINK_CHUNK_SAMPLES,
        };
        queue.push_spanned(chunk, span);
        start += UPLINK_CHUNK_SAMPLES as u64;
    });
    *pending_at = start;
}

impl Uplink {
    /// An uplink using `detector` with the given sizes.
    pub fn new(detector: Box<dyn VoiceDetector>, config: UplinkConfig) -> Self {
        let pre_roll = PreRoll::new(config.pre_roll);
        Self {
            detector,
            decimator: Decimator::uplink(),
            chunker: Chunker::new(),
            queue: SendQueue::new(config.held_max),
            speaking: false,
            tail_blocks: u32::try_from(config.speech_tail.as_nanos() / BLOCK_DURATION.as_nanos())
                .unwrap_or(u32::MAX),
            tail_left: 0,
            keep_open: false,
            gating: SendGating::Speech,
            discarding: true,
            passing: false,
            last_passed: None,
            pace: SendPace::new(pre_roll.capacity(), config.burst_factor),
            pre_roll,
            position: 0,
            pending_at: 0,
            sent: SentLevels::new(),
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

    /// Lets through speech only (the default) or every block, from the
    /// next block analysed. Continuous, the gate stays open whatever the
    /// detector says while the route holds or sends: pauses inside the
    /// speech reach the session, which keeps translating to the end.
    pub fn set_gating(&mut self, gating: SendGating) {
        self.gating = gating;
    }

    /// Current gating.
    pub fn gating(&self) -> SendGating {
        self.gating
    }

    /// Paces held audio at most `factor` times real time from the next
    /// block (1 is real time; 0 counts as 1). The allowance already gained
    /// is kept.
    pub fn set_burst_factor(&mut self, factor: u32) {
        self.pace.set_burst_factor(factor);
    }

    /// Sends evenly audio that comes in lumps, from the next block, or as
    /// it comes (the default). See [`SendPace::set_steady`].
    pub fn set_steady(&mut self, steady: bool) {
        self.pace.set_steady(steady);
    }

    /// Whether the gate is held open without speech: the tail kept open by
    /// the caller, or the continuous gating while a session takes or holds
    /// the audio.
    fn held_open(&self) -> bool {
        self.keep_open || (self.gating == SendGating::Continuous && !self.discarding)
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
        let at = self.position;
        self.position += count as u64;

        if voiced && !self.speaking {
            self.speaking = true;
            self.tail_left = 0;
            report.speech = Some(SpeechChange::Started);
            // Empty when speech resumes during the tail: the pre-roll is
            // only fed while nothing is being sent, so nothing is sent twice.
            self.drain_pre_roll(at);
        } else if !voiced && self.speaking {
            self.speaking = false;
            self.tail_left = self.tail_blocks;
            report.speech = Some(SpeechChange::Ended);
        }

        if self.is_sending() {
            if !self.passing && !self.speaking {
                if self.gating == SendGating::Continuous {
                    // Opened without speech: the pre-roll is what came just
                    // before, and everything goes out in order.
                    self.drain_pre_roll(at);
                } else {
                    // Reopened after the tail ran out: what the pre-roll
                    // holds came before, not after, what is sent next.
                    self.pre_roll.clear();
                }
            }
            self.passing = true;
            feed(
                &mut self.chunker,
                &mut self.queue,
                &mut self.pending_at,
                pcm,
                at,
            );
            self.last_passed = (!self.speaking).then(|| {
                let mut copy = [0_i16; BLOCK_UPLINK_SAMPLES];
                copy[..pcm.len()].copy_from_slice(pcm);
                (copy, pcm.len())
            });
            if !self.speaking {
                self.tail_left = self.tail_left.saturating_sub(1);
                if self.tail_left == 0 && !self.held_open() {
                    self.close_tail(&mut report);
                }
            }
        } else {
            if self.passing {
                // The tail was kept open past its length, then closed.
                self.close_tail(&mut report);
            }
            self.last_passed = None;
            self.pre_roll.push(pcm);
        }
        report
    }

    /// Queues what the pre-roll holds: the audio heard just before the
    /// block captured from uplink position `at`.
    fn drain_pre_roll(&mut self, at: u64) {
        let (chunker, queue, pending_at) =
            (&mut self.chunker, &mut self.queue, &mut self.pending_at);
        let mut from = at.saturating_sub(self.pre_roll.len() as u64);
        self.pre_roll.drain(|samples| {
            feed(chunker, queue, pending_at, samples, from);
            from += samples.len() as u64;
        });
    }

    /// The send tail ends: the last partial chunk is padded and queued.
    fn close_tail(&mut self, report: &mut UplinkReport) {
        let queue = &mut self.queue;
        let span = ChunkSpan {
            start: self.pending_at,
            len: self.chunker.pending(),
        };
        self.chunker.flush_padded(|c| queue.push_spanned(c, span));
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
        self.pace
            .block_elapsed(self.queue.len(), route != UplinkRoute::Send);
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
        self.discarding = route == UplinkRoute::Discard;
        match (route, tx) {
            (UplinkRoute::Discard, _) => {
                self.queue.clear();
                if !self.speaking {
                    // What passed the gate only because the route was not a
                    // discard yet belongs to the pre-roll: the last block
                    // (even if its tail just closed), or the partial chunk
                    // if longer. Both end with the last sample analysed.
                    let pending = self.chunker.pending_samples();
                    match self.last_passed.take() {
                        Some((block, len)) if len >= pending.len() => {
                            self.pre_roll.push(&block[..len]);
                        }
                        _ => self.pre_roll.push(pending),
                    }
                    self.tail_left = 0;
                    self.passing = false;
                    self.chunker.clear();
                }
            }
            (UplinkRoute::Send, Some(tx)) => {
                self.last_passed = None;
                self.drain(tx, report);
            }
            _ => self.last_passed = None,
        }
    }

    /// Sends held chunks within the burst allowance.
    fn drain(&mut self, tx: &mut dyn SessionTx, report: &mut UplinkReport) {
        while self.pace.allows_chunk() {
            let Some(chunk) = self.queue.front() else {
                break;
            };
            match tx.send_audio(chunk) {
                Ok(()) => {
                    if let Some(span) = self.queue.front_span() {
                        self.sent.record(span.start, &chunk[..span.len]);
                    }
                    self.queue.pop();
                    self.pace.chunk_sent();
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
    /// the tail kept open, or the continuous gating while not discarded).
    pub fn is_sending(&self) -> bool {
        self.speaking || self.tail_left > 0 || self.held_open()
    }

    /// Whether speech is detected now (without the tail).
    pub fn is_speaking(&self) -> bool {
        self.speaking
    }

    /// Blocks analysed so far: the ordinal of the next one (see
    /// [`Uplink::take_sent`]). Never reset.
    pub fn analysed_blocks(&self) -> u64 {
        self.position / BLOCK_UPLINK_SAMPLES as u64
    }

    /// Hands the peak of every block of audio sent since the last call to
    /// `f` (ordinal of the block when analysed, linear peak), oldest
    /// first. Padding is not audio and is left out.
    pub fn take_sent(&mut self, f: impl FnMut(u64, f32)) {
        self.sent.take(f);
    }

    /// Chunks waiting to be sent.
    pub fn queued_chunks(&self) -> usize {
        self.queue.len()
    }

    /// Chunks waiting that should have gone out by now: none while a steady
    /// pace catches up.
    pub fn overdue_chunks(&self) -> usize {
        if self.pace.is_catching_up() {
            0
        } else {
            self.queue.len()
        }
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
        self.last_passed = None;
        self.speaking = false;
        self.tail_left = 0;
        self.keep_open = false;
        self.discarding = true;
        self.passing = false;
        self.pace.reset();
    }
}

impl std::fmt::Debug for Uplink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Uplink")
            .field("speaking", &self.speaking)
            .field("tail_left", &self.tail_left)
            .field("keep_open", &self.keep_open)
            .field("gating", &self.gating)
            .field("queued_chunks", &self.queue.len())
            .finish()
    }
}

#[cfg(test)]
#[path = "uplink_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "uplink_sent_tests.rs"]
mod sent_tests;
