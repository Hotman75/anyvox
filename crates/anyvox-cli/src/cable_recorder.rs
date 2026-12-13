//! Records the recording end of the virtual cable on its own thread, to
//! capture what a call application would hear.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyvox_audio_win::EndpointCapture;
use anyvox_core::audio::format::BLOCK_SAMPLES;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::source::AudioSource;

use crate::timeline::Timeline;

/// Polling period of the capture.
const POLL: Duration = Duration::from_millis(10);

/// What the cable recorded.
#[derive(Debug)]
pub struct CableRecording {
    /// Mono samples at 48 kHz.
    pub samples: Vec<f32>,
    /// When each sample was heard (the capture runs continuously).
    pub timeline: Timeline,
    /// Samples the capture dropped because they were read too late.
    pub glitched_samples: u64,
}

/// A running recording; [`CableRecorder::finish`] returns the samples.
/// Dropped without `finish` (an error path), it stops and joins its thread.
#[derive(Debug)]
pub struct CableRecorder {
    /// When the capture stream started (first recorded sample).
    started: Instant,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<(Vec<f32>, u64)>>,
}

impl CableRecorder {
    /// Opens `device` and starts recording.
    pub fn start(device: &DeviceId) -> Result<Self, ErrorCode> {
        let mut capture = EndpointCapture::open(device)?;
        let started = Instant::now();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("anyvox-cable-recorder".to_owned())
            .spawn(move || {
                let mut recorded = Vec::new();
                let mut block = vec![0.0_f32; BLOCK_SAMPLES];
                while !flag.load(Ordering::Relaxed) {
                    loop {
                        let read = capture.read(&mut block);
                        recorded.extend_from_slice(&block[..read]);
                        if read < block.len() {
                            break;
                        }
                    }
                    thread::sleep(POLL);
                }
                (recorded, capture.health().glitched_samples)
            })
            .map_err(|_| ErrorCode::Internal)?;
        Ok(Self {
            started,
            stop,
            thread: Some(thread),
        })
    }

    /// Stops recording and returns what was captured, when it was heard
    /// and how many samples the capture lost.
    pub fn finish(mut self) -> io::Result<CableRecording> {
        let (samples, glitched_samples) = self
            .stop_thread()
            .ok_or_else(|| io::Error::other("cable recorder stopped"))?;
        Ok(CableRecording {
            samples,
            timeline: Timeline::new(self.started, Vec::new()),
            glitched_samples,
        })
    }

    /// Stops the thread and returns what it recorded and the samples it
    /// lost, if it ran to the end.
    fn stop_thread(&mut self) -> Option<(Vec<f32>, u64)> {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take()?.join().ok()
    }
}

impl Drop for CableRecorder {
    fn drop(&mut self) {
        self.stop_thread();
    }
}
