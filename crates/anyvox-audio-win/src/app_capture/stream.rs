//! One attachment to an application: a process loopback client on its
//! topmost process, the process tree included, read until the process ends.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use anyvox_core::audio::ring::RingProducer;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::stream_health::StreamState;
use wasapi::{AudioCaptureClient, AudioClient, Direction, Handle, StreamMode};

use super::silence::SilenceTracker;
use super::status::AppCaptureShared;
use super::{APP_CHANNELS, ENGINE_BUFFER_HNS};
use crate::apps::{ProcessHandle, app_id_from_path};
use crate::error::device_error;
use crate::format::{SAMPLE_BYTES, decode_to_mono};
use crate::stream_thread::stop_requested;

/// Longest wait for one engine event before checking the stop flag again.
const EVENT_WAIT_MS: u32 = 100;

/// How often the captured process is checked for its end.
const PROCESS_CHECK: Duration = Duration::from_millis(250);

/// The process loopback delivers a packet every 10 ms even in silence
/// (J0-8): this long without one means it is stuck and is reopened.
const WATCHDOG: Duration = Duration::from_secs(2);

/// Largest packet read at once: 1 s. The engine buffer size reported in
/// process loopback mode is meaningless (J0-8), so the buffers are sized
/// here, once, and the loop never allocates.
const MAX_PACKET_FRAMES: usize = 48_000;

/// Why an attachment ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AttachEnd {
    /// The owner asked to stop.
    Stopped,
    /// The captured process ended: the application is looked for again.
    ProcessEnded,
    /// The capture failed or went quiet without packets: reopened.
    Lost,
}

pub(super) struct AppStream {
    client: AudioClient,
    event: Handle,
    capture: AudioCaptureClient,
    process: ProcessHandle,
    bytes: Vec<u8>,
    interleaved: Vec<f32>,
    mono: Vec<f32>,
    first_packet: bool,
}

impl AppStream {
    /// Opens a capture of process `pid` and its tree, after checking that
    /// it still runs the executable of `app` (its id may have been reused).
    pub(super) fn open(app: &AppId, pid: u32) -> Result<Self, ErrorCode> {
        let process = ProcessHandle::open(pid).ok_or(ErrorCode::AppNotFound)?;
        let runs_app = process
            .image_path()
            .is_some_and(|path| &app_id_from_path(&path) == app);
        if !runs_app || process.has_exited() {
            return Err(ErrorCode::AppNotFound);
        }
        // Always the whole tree: the other mode captures everything *but*
        // the tree (J0-8).
        let mut client = AudioClient::new_application_loopback_client(pid, true)
            .map_err(|_| ErrorCode::AppCaptureUnsupported)?;
        let mode = StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: ENGINE_BUFFER_HNS,
        };
        client
            .initialize_client(
                &crate::format::stream_format(APP_CHANNELS),
                Direction::Capture,
                mode,
                None,
            )
            .map_err(|err| device_error(&err))?;
        let event = client
            .set_get_eventhandle()
            .map_err(|err| device_error(&err))?;
        let capture = client
            .get_audiocaptureclient()
            .map_err(|err| device_error(&err))?;
        let samples = MAX_PACKET_FRAMES * APP_CHANNELS;
        Ok(Self {
            client,
            event,
            capture,
            process,
            bytes: vec![0; samples * SAMPLE_BYTES],
            interleaved: vec![0.0; samples],
            mono: vec![0.0; MAX_PACKET_FRAMES],
            first_packet: true,
        })
    }

    /// Captures until the owner stops it, the process ends or the capture
    /// fails.
    pub(super) fn run(
        mut self,
        producer: &mut RingProducer,
        shared: &AppCaptureShared,
        silence: &mut SilenceTracker,
        stop: &AtomicBool,
    ) -> AttachEnd {
        if self.client.start_stream().is_err() {
            return AttachEnd::Lost;
        }
        shared.set_attached(true);
        let mut last_packet = Instant::now();
        let mut last_check = Instant::now();
        let end = loop {
            if stop_requested(stop) {
                break AttachEnd::Stopped;
            }
            if last_check.elapsed() >= PROCESS_CHECK {
                last_check = Instant::now();
                if self.process.has_exited() {
                    break AttachEnd::ProcessEnded;
                }
            }
            // A timeout is unusual here (packets come every 10 ms): read
            // anyway, the watchdog judges.
            let _ = self.event.wait_for_event(EVENT_WAIT_MS);
            match self.drain(producer, shared, silence) {
                Ok(0) => {
                    if last_packet.elapsed() > WATCHDOG {
                        break AttachEnd::Lost;
                    }
                }
                Ok(_) => {
                    last_packet = Instant::now();
                    shared.health.set(StreamState::Running);
                    shared.set_silent(silence.is_silent());
                    shared.wake();
                }
                Err(_) => break AttachEnd::Lost,
            }
        };
        let _ = self.client.stop_stream();
        end
    }

    /// Reads every pending packet; returns how many frames were read.
    fn drain(
        &mut self,
        producer: &mut RingProducer,
        shared: &AppCaptureShared,
        silence: &mut SilenceTracker,
    ) -> Result<usize, ErrorCode> {
        let block = APP_CHANNELS * SAMPLE_BYTES;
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
            let mono = decode_to_mono(packet, APP_CHANNELS, &mut self.interleaved, &mut self.mono);
            silence.update(&self.mono[..mono]);
            let taken = producer.push(&self.mono[..mono]);
            shared.health.add_glitches(mono - taken);
            if info.flags.data_discontinuity && !self.first_packet {
                shared.health.add_glitches(mono);
            }
            self.first_packet = false;
            total += frames;
        }
    }
}
