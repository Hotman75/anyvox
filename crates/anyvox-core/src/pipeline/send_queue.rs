//! Queue of uplink chunks waiting to be sent.
//!
//! Holds speech (pre-roll included) while a session opens or reconnects,
//! 5 s by default. When full, the oldest chunk is dropped and counted.
//! Each chunk may carry where its audio was captured ([`ChunkSpan`]), for
//! the sound traces.
//! Storage is allocated once, at construction.

use std::fmt;
use std::time::Duration;

use crate::audio::chunker::UplinkChunk;
use crate::audio::format::{UPLINK_CHUNK_DURATION, UPLINK_CHUNK_SAMPLES};

/// Default amount of audio held.
pub const DEFAULT_HELD_AUDIO: Duration = Duration::from_secs(5);

/// Where a chunk's audio was captured: the uplink position (samples
/// analysed before it) of its first sample, and how many of its samples are
/// audio, the rest being padding. Zero length: not known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChunkSpan {
    /// Uplink position of the first sample.
    pub start: u64,
    /// Samples of audio from the start.
    pub len: usize,
}

/// Fixed-capacity FIFO of uplink chunks that drops the oldest when full.
pub struct SendQueue {
    chunks: Box<[UplinkChunk]>,
    spans: Box<[ChunkSpan]>,
    start: usize,
    len: usize,
    dropped: u64,
}

impl SendQueue {
    /// A queue holding up to `duration` of audio (one chunk at least).
    pub fn new(duration: Duration) -> Self {
        let chunks = duration.as_nanos() / UPLINK_CHUNK_DURATION.as_nanos();
        let capacity = usize::try_from(chunks).unwrap_or(usize::MAX).max(1);
        Self {
            chunks: vec![[0; UPLINK_CHUNK_SAMPLES]; capacity].into_boxed_slice(),
            spans: vec![ChunkSpan::default(); capacity].into_boxed_slice(),
            start: 0,
            len: 0,
            dropped: 0,
        }
    }

    /// Appends a copy of `chunk`, dropping the oldest chunk if full.
    pub fn push(&mut self, chunk: &UplinkChunk) {
        self.push_spanned(chunk, ChunkSpan::default());
    }

    /// Like [`SendQueue::push`], recording where the chunk was captured.
    pub fn push_spanned(&mut self, chunk: &UplinkChunk, span: ChunkSpan) {
        let capacity = self.chunks.len();
        if self.len == capacity {
            self.start = (self.start + 1) % capacity;
            self.len -= 1;
            self.dropped += 1;
        }
        let slot = (self.start + self.len) % capacity;
        self.chunks[slot] = *chunk;
        self.spans[slot] = span;
        self.len += 1;
    }

    /// Oldest chunk, if any.
    pub fn front(&self) -> Option<&UplinkChunk> {
        (self.len > 0).then(|| &self.chunks[self.start])
    }

    /// Where the oldest chunk was captured, if any chunk waits.
    pub fn front_span(&self) -> Option<ChunkSpan> {
        (self.len > 0).then(|| self.spans[self.start])
    }

    /// Removes the oldest chunk.
    pub fn pop(&mut self) {
        if self.len > 0 {
            self.start = (self.start + 1) % self.chunks.len();
            self.len -= 1;
        }
    }

    /// Removes every chunk (not counted as dropped).
    pub fn clear(&mut self) {
        self.start = 0;
        self.len = 0;
    }

    /// Chunks waiting.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether no chunk waits.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Most chunks held.
    pub fn capacity(&self) -> usize {
        self.chunks.len()
    }

    /// Chunks dropped so far because the queue was full.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

impl Default for SendQueue {
    fn default() -> Self {
        Self::new(DEFAULT_HELD_AUDIO)
    }
}

impl fmt::Debug for SendQueue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendQueue")
            .field("capacity", &self.chunks.len())
            .field("len", &self.len)
            .field("dropped", &self.dropped)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(value: i16) -> UplinkChunk {
        [value; UPLINK_CHUNK_SAMPLES]
    }

    #[test]
    fn default_holds_five_seconds() {
        assert_eq!(SendQueue::default().capacity(), 50);
    }

    #[test]
    fn drops_oldest_when_full() {
        let mut queue = SendQueue::new(Duration::from_millis(300));
        for v in 1..=5 {
            queue.push(&chunk(v));
        }
        assert_eq!(queue.len(), 3);
        assert_eq!(queue.dropped(), 2);
        let mut order = Vec::new();
        while let Some(front) = queue.front() {
            order.push(front[0]);
            queue.pop();
        }
        assert_eq!(order, [3, 4, 5]);
    }

    #[test]
    fn spans_follow_their_chunks() {
        let mut queue = SendQueue::new(Duration::from_millis(200));
        queue.push(&chunk(1));
        assert_eq!(queue.front_span(), Some(ChunkSpan::default()));
        for v in 2..=3 {
            let span = ChunkSpan {
                start: v as u64 * 100,
                len: 10,
            };
            queue.push_spanned(&chunk(v), span);
        }
        assert_eq!(queue.front().map(|c| c[0]), Some(2));
        assert_eq!(queue.front_span().map(|s| s.start), Some(200));
        queue.pop();
        assert_eq!(queue.front_span().map(|s| s.start), Some(300));
        queue.pop();
        assert_eq!(queue.front_span(), None);
    }
}
