//! Fake translation: input audio comes back as 24 kHz output, with usage
//! reports and the spontaneous messages the real service sends.
//!
//! The "translation" is the input upsampled from 16 kHz to 24 kHz, so tests
//! can check audio goes through. Usage mirrors the observation: one
//! `usageMetadata` per second of input audio, 25 input and 25 output tokens
//! each, as a per-message count (not a running total).

use std::time::Duration;

use tokio::time::Instant;

use crate::behavior::pacing::{Pacer, Pacing};
use crate::timescale::TimeScale;
use crate::wire;

/// Input samples per second (16 kHz).
const INPUT_RATE: usize = 16_000;
/// Input samples turned into one output block of 0.25 s.
const INPUT_PER_BLOCK: usize = INPUT_RATE / 4;
/// Most zero blocks sent in one wake-up, so a late timer cannot flood.
const MAX_ZERO_CATCH_UP: usize = 16;

/// How the fake translates (scenario time).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranslateBehavior {
    /// Output pace, bursts and latency.
    pub pacing: Pacing,
    /// Tokens reported per second of input, for input and for output
    /// (observed: 25).
    pub tokens_per_second: u64,
    /// Sends `sessionResumptionUpdate` every second, as the service does
    /// unasked.
    pub resumption_updates: bool,
    /// After `audioStreamEnd`, once the output is drained, sends blocks of
    /// zeros without end (observed on the service).
    pub zero_tail: bool,
    /// Sends one piece of each transcription per second of input: the words
    /// spoken, then their translation (observed on the service).
    pub transcriptions: bool,
}

impl Default for TranslateBehavior {
    fn default() -> Self {
        Self {
            pacing: Pacing::default(),
            tokens_per_second: 25,
            resumption_updates: true,
            zero_tail: false,
            transcriptions: false,
        }
    }
}

/// Running state of the fake translation on one connection (wall clock).
#[derive(Debug)]
pub(crate) struct Translator {
    pacer: Pacer,
    latency: Duration,
    block: Duration,
    output_block_samples: usize,
    tokens_per_second: u64,
    pending: Vec<i16>,
    unreported_samples: u64,
    zero_tail: bool,
    next_zero: Option<Instant>,
    resumption_every: Option<Duration>,
    next_resumption: Option<Instant>,
    resumption_count: u64,
    transcriptions: bool,
    transcribed: u64,
}

impl Translator {
    pub(crate) fn new(behavior: &TranslateBehavior, scale: TimeScale, now: Instant) -> Self {
        let block = scale.to_wall(behavior.pacing.block);
        let resumption_every = behavior
            .resumption_updates
            .then(|| scale.to_wall(Duration::from_secs(1)));
        Self {
            pacer: Pacer::new(block, behavior.pacing.burst_blocks)
                .with_jitter(scale.to_wall(behavior.pacing.jitter), behavior.pacing.seed),
            latency: scale.to_wall(behavior.pacing.latency),
            block,
            output_block_samples: INPUT_PER_BLOCK * 3 / 2,
            tokens_per_second: behavior.tokens_per_second,
            pending: Vec::new(),
            unreported_samples: 0,
            zero_tail: behavior.zero_tail,
            next_zero: None,
            resumption_every,
            next_resumption: resumption_every.map(|every| now + every),
            resumption_count: 0,
            transcriptions: behavior.transcriptions,
            transcribed: 0,
        }
    }

    /// Client audio arrived; returns the usage reports and transcriptions it
    /// completes.
    pub(crate) fn on_audio(&mut self, samples: &[i16], now: Instant) -> Vec<String> {
        self.next_zero = None;
        self.pending.extend_from_slice(samples);
        while self.pending.len() >= INPUT_PER_BLOCK {
            let block: Vec<i16> = self.pending.drain(..INPUT_PER_BLOCK).collect();
            self.pacer.push(now + self.latency, upsample(&block));
        }
        self.unreported_samples += samples.len() as u64;
        let mut out = Vec::new();
        while self.unreported_samples >= INPUT_RATE as u64 {
            self.unreported_samples -= INPUT_RATE as u64;
            out.push(wire::usage(self.tokens_per_second, self.tokens_per_second));
            if self.transcriptions {
                self.transcribed += 1;
                let count = self.transcribed;
                out.push(wire::input_transcription(&format!(" spoken{count}")));
                out.push(wire::output_transcription(&format!(" translated{count}")));
            }
        }
        out
    }

    /// `audioStreamEnd`: flushes the partial block and the partial usage.
    pub(crate) fn on_stream_end(&mut self, now: Instant) -> Vec<String> {
        if !self.pending.is_empty() {
            let block = std::mem::take(&mut self.pending);
            self.pacer.push(now + self.latency, upsample(&block));
        }
        let mut out = Vec::new();
        let tokens = (self.unreported_samples * self.tokens_per_second + INPUT_RATE as u64 / 2)
            / INPUT_RATE as u64;
        self.unreported_samples = 0;
        if tokens > 0 {
            out.push(wire::usage(tokens, tokens));
        }
        if self.zero_tail {
            self.next_zero = Some(now + self.block);
        }
        out
    }

    /// Next instant something is due.
    pub(crate) fn next_due(&self) -> Option<Instant> {
        [self.pacer.next_due(), self.next_zero, self.next_resumption]
            .into_iter()
            .flatten()
            .min()
    }

    /// Messages due at `now`.
    pub(crate) fn poll(&mut self, now: Instant) -> Vec<String> {
        let mut out: Vec<String> = self
            .pacer
            .take_due(now)
            .iter()
            .map(|block| wire::audio(block))
            .collect();
        if let Some(mut due) = self.next_zero {
            if self.pacer.is_empty() {
                let mut sent = 0;
                while due <= now && sent < MAX_ZERO_CATCH_UP {
                    out.push(wire::audio(&vec![0; self.output_block_samples]));
                    due += self.block;
                    sent += 1;
                }
                if due <= now {
                    due = now + self.block;
                }
            } else if due <= now {
                due = now + self.block;
            }
            self.next_zero = Some(due);
        }
        if let (Some(every), Some(due)) = (self.resumption_every, self.next_resumption)
            && due <= now
        {
            self.resumption_count += 1;
            out.push(wire::resumption_update(self.resumption_count));
            self.next_resumption = Some((due + every).max(now));
        }
        out
    }
}

/// 16 kHz to 24 kHz: every two input samples become three.
fn upsample(input: &[i16]) -> Vec<i16> {
    let mut out = Vec::with_capacity(input.len() * 3 / 2 + 1);
    for pair in input.chunks(2) {
        let a = pair[0];
        let b = pair.get(1).copied().unwrap_or(a);
        out.push(a);
        out.push(((i32::from(a) + i32::from(b)) / 2) as i16);
        out.push(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsamples_two_to_three() {
        assert_eq!(
            upsample(&[0, 100, 200, 300]),
            vec![0, 50, 100, 200, 250, 300]
        );
    }

    #[tokio::test]
    async fn reports_usage_per_second_of_input() {
        let now = Instant::now();
        let behavior = TranslateBehavior {
            resumption_updates: false,
            ..TranslateBehavior::default()
        };
        let mut translator = Translator::new(&behavior, TimeScale::REAL_TIME, now);
        assert!(translator.on_audio(&[1; 8_000], now).is_empty());
        assert_eq!(translator.on_audio(&[1; 8_000], now).len(), 1);
        // Two seconds of input give eight output blocks of 0.25 s.
        let first = translator.poll(now);
        assert_eq!(first.len(), 1);
        // Half a second more, then the end of stream: 13 tokens (12.5 rounded).
        translator.on_audio(&[1; 8_000], now);
        let tail = translator.on_stream_end(now);
        assert_eq!(tail.len(), 1);
        assert!(tail[0].contains("\"promptTokenCount\":13"));
    }
}
