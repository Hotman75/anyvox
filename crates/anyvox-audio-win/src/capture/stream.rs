//! The capture thread: reads engine packets, converts them and queues them
//! for the core.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use anyvox_core::audio::ring::RingProducer;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::stream_health::StreamState;
use wasapi::{AudioCaptureClient, Direction};

use super::CaptureShared;
use crate::client::{OpenedClient, open_client};
use crate::error::device_error;
use crate::format::{SAMPLE_BYTES, decode_to_mono};
use crate::stream_thread::{OpenReply, stop_requested};
use crate::supervisor::{RunEnd, supervise};

/// Engine buffer requested for capture.
const ENGINE_BUFFER: Duration = Duration::from_millis(50);

/// Longest wait for one engine event before checking the stop flag again.
const EVENT_WAIT_MS: u32 = 100;

/// A microphone endpoint delivers a packet every engine period, even in
/// silence: this long without one means it is stuck and is reopened. Not
/// applied to a loopback capture, which receives nothing while its playback
/// endpoint is silent; a lost endpoint is still seen there through the
/// errors of the polled packet size.
const WATCHDOG: Duration = Duration::from_secs(2);

/// Entry point of the capture thread.
pub(super) fn run(
    id: &str,
    mut producer: RingProducer,
    shared: &CaptureShared,
    stop: &AtomicBool,
    reply: OpenReply,
) {
    supervise(
        stop,
        reply,
        &shared.health,
        || CaptureStream::open(id),
        |stream| stream.run(&mut producer, shared, stop),
    );
}

struct CaptureStream {
    opened: OpenedClient,
    capture: AudioCaptureClient,
    bytes: Vec<u8>,
    interleaved: Vec<f32>,
    mono: Vec<f32>,
    /// No packet read yet: the engine flags the first one after a start as
    /// discontinuous, which is no loss.
    first_packet: bool,
}

impl CaptureStream {
    fn open(id: &str) -> Result<Self, ErrorCode> {
        let opened = open_client(id, Direction::Capture, ENGINE_BUFFER)?;
        let capture = opened
            .client
            .get_audiocaptureclient()
            .map_err(|err| device_error(&err))?;
        // A packet never exceeds the engine buffer; size everything for it
        // once, here, so the loop never allocates.
        let samples = opened.buffer_frames * opened.channels;
        Ok(Self {
            bytes: vec![0; samples * SAMPLE_BYTES],
            interleaved: vec![0.0; samples],
            mono: vec![0.0; opened.buffer_frames],
            first_packet: true,
            capture,
            opened,
        })
    }

    fn run(
        mut self,
        producer: &mut RingProducer,
        shared: &CaptureShared,
        stop: &AtomicBool,
    ) -> RunEnd {
        if self.opened.client.start_stream().is_err() {
            return RunEnd::Lost;
        }
        let loopback = self.opened.loopback;
        if loopback {
            // Silence delivers nothing here: started is running.
            shared.health.set(StreamState::Running);
        }
        let stuck = |last_packet: Instant| !loopback && last_packet.elapsed() > WATCHDOG;
        let mut last_packet = Instant::now();
        let end = loop {
            if stop_requested(stop) {
                break RunEnd::Stopped;
            }
            if self.opened.event.wait_for_event(EVENT_WAIT_MS).is_err() {
                if stuck(last_packet) {
                    break RunEnd::Lost;
                }
                if !loopback {
                    continue;
                }
                // No event in loopback: poll, so a lost endpoint is noticed
                // through the error even while nothing plays.
            }
            match self.drain(producer, shared) {
                Ok(0) => {
                    if stuck(last_packet) {
                        break RunEnd::Lost;
                    }
                }
                Ok(_) => {
                    last_packet = Instant::now();
                    shared.health.set(StreamState::Running);
                    wake(shared);
                }
                Err(_) => break RunEnd::Lost,
            }
        };
        let _ = self.opened.client.stop_stream();
        end
    }

    /// Reads every pending packet; returns how many frames were read.
    fn drain(
        &mut self,
        producer: &mut RingProducer,
        shared: &CaptureShared,
    ) -> Result<usize, ErrorCode> {
        let channels = self.opened.channels;
        let block = channels * SAMPLE_BYTES;
        let mut total = 0;
        loop {
            let pending = self
                .capture
                .get_next_packet_size()
                .map_err(|err| device_error(&err))?
                .unwrap_or(0) as usize;
            if pending == 0 {
                return Ok(total);
            }
            let (frames, info) = self
                .capture
                .read_from_device(&mut self.bytes)
                .map_err(|err| device_error(&err))?;
            let frames = frames as usize;
            if frames == 0 {
                return Ok(total);
            }
            let packet = frames
                .checked_mul(block)
                .and_then(|len| self.bytes.get(..len))
                .ok_or(ErrorCode::Internal)?;
            let mono = decode_to_mono(packet, channels, &mut self.interleaved, &mut self.mono);
            let taken = producer.push(&self.mono[..mono]);
            shared.health.add_glitches(mono - taken);
            if info.flags.data_discontinuity && !self.first_packet {
                // The engine lost audio before this packet, of unknown length:
                // counted as one packet's worth.
                shared.health.add_glitches(mono);
            }
            self.first_packet = false;
            total += frames;
        }
    }
}

/// Wakes the core. The callback is cloned under the lock and called after
/// it is released, so the owner replacing it is never held up by it.
fn wake(shared: &CaptureShared) {
    let notify = match shared.notify.try_lock() {
        Ok(slot) => slot.clone(),
        Err(_) => None,
    };
    if let Some(notify) = notify {
        notify.notify();
    }
}
