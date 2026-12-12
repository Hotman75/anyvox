//! J1-15: the engine thread keeps its 10 ms cadence whatever the shell does.

mod engine_support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES};
use anyvox_core::engine::worker;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::session::policy::Policy;
use engine_support::{MIC, worker_deps};

/// How long the shell floods the engine with commands.
const FLOOD: Duration = Duration::from_millis(300);
/// Pause between two flooding commands: faster than the engine applies
/// them, slow enough to keep the queue small.
const PACE: Duration = Duration::from_micros(1);

/// A shell sending commands without pause (here the translation switch,
/// which changes the snapshot every time) must not starve the ticks: the
/// microphone keeps being read during the flood.
#[test]
fn a_command_flood_does_not_stop_the_ticks() {
    let (deps, devices, _service) = worker_deps();
    let (handle, events, worker) = worker::spawn(deps, Policy::default()).expect("started");
    let mic = devices.capture(&DeviceId::new(MIC)).expect("mic opened");
    let stop = Arc::new(AtomicBool::new(false));
    let flooder = {
        let handle = handle.clone();
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            let mut next = Instant::now();
            while !stop.load(Ordering::Relaxed) {
                if Instant::now() >= next {
                    handle.send(EngineCommand::ToggleTranslation);
                    next += PACE;
                }
                std::hint::spin_loop();
            }
        })
    };

    let silence = vec![0.0_f32; BLOCK_SAMPLES];
    let start = Instant::now();
    let mut worst = 0;
    while start.elapsed() < FLOOD {
        mic.push(&silence);
        worst = worst.max(mic.pending());
        thread::sleep(BLOCK_DURATION);
    }
    let pending = mic.pending();
    stop.store(true, Ordering::Relaxed);
    flooder.join().expect("flooder");
    drop(events);
    drop(worker);
    assert!(
        pending <= 5 * BLOCK_SAMPLES,
        "{} blocks left unread (worst {})",
        pending / BLOCK_SAMPLES,
        worst / BLOCK_SAMPLES
    );
}
