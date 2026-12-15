//! The playback thread: keeps the engine buffer fed from the core's queue.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::audio::ring::RingConsumer;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::stream_health::StreamState;
use wasapi::AudioRenderClient;

use super::RenderShared;
use super::open::open_render_client;
use super::starvation::LastWrite;
use crate::client::OpenedClient;
use crate::error::device_error;
use crate::format::{SAMPLE_BYTES, encode_from_mono};
use crate::stream_thread::{OpenReply, stop_requested};
use crate::supervisor::{RunEnd, supervise};

/// Engine buffer requested for playback.
const ENGINE_BUFFER: Duration = Duration::from_millis(40);

/// Below one engine period (10 ms) of audio, the engine would run dry before
/// the next event: silence is added up to that level, and no earlier, so no
/// needless silence or delay is inserted.
const LOW_WATER_FRAMES: usize = INTERNAL_SAMPLE_RATE as usize / 100;

/// Longest wait for one engine event before checking the stop flag again.
const EVENT_WAIT_MS: u32 = 100;

/// The engine asks for audio every period; this long without an event means
/// the endpoint is stuck and is reopened.
const WATCHDOG: Duration = Duration::from_secs(2);

/// Entry point of the playback thread.
pub(super) fn run(
    id: &str,
    mut consumer: RingConsumer,
    shared: &RenderShared,
    stop: &AtomicBool,
    reply: OpenReply,
) {
    // Silence before the first audio is expected, not a glitch; this
    // survives reopenings.
    let mut audio_started = false;
    supervise(
        stop,
        reply,
        &shared.health,
        || RenderStream::open(id),
        |stream| stream.run(&mut consumer, shared, stop, &mut audio_started),
    );
    shared.engine_queued.store(0, Ordering::Relaxed);
}

struct RenderStream {
    opened: OpenedClient,
    render: AudioRenderClient,
    mono: Vec<f32>,
    bytes: Vec<u8>,
    /// `None` until the engine runs.
    last_write: Option<LastWrite>,
}

impl RenderStream {
    fn open(id: &str) -> Result<Self, ErrorCode> {
        let opened = open_render_client(id, ENGINE_BUFFER)?;
        let render = opened
            .client
            .get_audiorenderclient()
            .map_err(|err| device_error(&err))?;
        // Sized once for a full engine buffer: the loop never allocates.
        let frames = opened.buffer_frames;
        Ok(Self {
            mono: vec![0.0; frames],
            bytes: Vec::with_capacity(frames * opened.channels * SAMPLE_BYTES),
            render,
            opened,
            last_write: None,
        })
    }

    /// Plays until stopped or lost. Whatever the end, the engine buffer is
    /// gone afterwards, so it no longer counts as queued audio.
    fn run(
        self,
        consumer: &mut RingConsumer,
        shared: &RenderShared,
        stop: &AtomicBool,
        audio_started: &mut bool,
    ) -> RunEnd {
        let end = self.play(consumer, shared, stop, audio_started);
        shared.engine_queued.store(0, Ordering::Relaxed);
        end
    }

    fn play(
        mut self,
        consumer: &mut RingConsumer,
        shared: &RenderShared,
        stop: &AtomicBool,
        audio_started: &mut bool,
    ) -> RunEnd {
        shared
            .engine_capacity
            .store(self.opened.buffer_frames, Ordering::Relaxed);
        // Prime the engine before starting it.
        if self.feed(consumer, shared, audio_started).is_err()
            || self.opened.client.start_stream().is_err()
        {
            return RunEnd::Lost;
        }
        // The engine starts consuming now, not when it was primed.
        self.last_write = None;
        shared.health.set(StreamState::Running);
        let mut last_event = Instant::now();
        let end = loop {
            if stop_requested(stop) {
                break RunEnd::Stopped;
            }
            if self.opened.event.wait_for_event(EVENT_WAIT_MS).is_err() {
                if last_event.elapsed() > WATCHDOG {
                    break RunEnd::Lost;
                }
                continue;
            }
            last_event = Instant::now();
            if self.feed(consumer, shared, audio_started).is_err() {
                break RunEnd::Lost;
            }
        };
        let _ = self.opened.client.stop_stream();
        end
    }

    /// Moves queued audio into the free part of the engine buffer and tops
    /// the engine up with silence when it would otherwise run dry.
    fn feed(
        &mut self,
        consumer: &mut RingConsumer,
        shared: &RenderShared,
        audio_started: &mut bool,
    ) -> Result<(), ErrorCode> {
        let buffer = self.opened.buffer_frames;
        let padding = (self
            .opened
            .client
            .get_current_padding()
            .map_err(|err| device_error(&err))? as usize)
            .min(buffer);
        let now = Instant::now();
        if *audio_started && let Some(last) = self.last_write {
            shared.health.add_glitches(last.missing(padding, now));
        }
        let space = buffer - padding;
        let mut frames = consumer.pop(&mut self.mono[..space]);
        if frames > 0 {
            *audio_started = true;
        }
        let low_water = LOW_WATER_FRAMES.min(buffer);
        if padding + frames < low_water {
            let silence = (low_water - padding - frames).min(space - frames);
            self.mono[frames..frames + silence].fill(0.0);
            frames += silence;
            if *audio_started {
                shared.health.add_glitches(silence);
            }
        }
        if frames > 0 {
            encode_from_mono(&self.mono[..frames], self.opened.channels, &mut self.bytes);
            self.render
                .write_to_device(&self.bytes, None)
                .map_err(|err| device_error(&err))?;
        }
        self.last_write = Some(LastWrite::new(now, padding + frames));
        shared
            .engine_queued
            .store(padding + frames, Ordering::Relaxed);
        Ok(())
    }
}
