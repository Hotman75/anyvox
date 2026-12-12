//! Records the recording end of the virtual cable on its own thread, to
//! capture what a call application would hear.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyvox_audio_win::EndpointCapture;
use anyvox_core::audio::format::BLOCK_SAMPLES;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::source::AudioSource;

/// Polling period of the capture.
const POLL: Duration = Duration::from_millis(10);

/// A running recording; [`CableRecorder::finish`] returns the samples.
/// Dropped without `finish` (an error path), it stops and joins its thread.
#[derive(Debug)]
pub struct CableRecorder {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Vec<f32>>>,
}

impl CableRecorder {
    /// Opens `device` and starts recording.
    pub fn start(device: &DeviceId) -> Result<Self, ErrorCode> {
        let mut capture = EndpointCapture::open(device)?;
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
                recorded
            })
            .map_err(|_| ErrorCode::Internal)?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }

    /// Stops recording and returns what was captured (mono, 48 kHz).
    pub fn finish(mut self) -> io::Result<Vec<f32>> {
        self.stop_thread()
            .ok_or_else(|| io::Error::other("cable recorder stopped"))
    }

    /// Stops the thread and returns what it recorded, if it ran to the end.
    fn stop_thread(&mut self) -> Option<Vec<f32>> {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take()?.join().ok()
    }
}

impl Drop for CableRecorder {
    fn drop(&mut self) {
        self.stop_thread();
    }
}
