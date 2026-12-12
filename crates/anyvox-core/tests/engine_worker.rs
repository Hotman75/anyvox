//! J1-15: the engine thread keeps its 10 ms cadence whatever the shell does,
//! and its last events go out, or are counted as missed, when it stops.

mod engine_support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::{BLOCK_DURATION, BLOCK_SAMPLES};
use anyvox_core::engine::event_outbox::{BACKLOG_CAPACITY, CHANNEL_CAPACITY};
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

/// A shell that stops reading events: once the channel and the backlog are
/// full, events are dropped and their count shows in the snapshot.
#[test]
fn events_missed_by_the_shell_are_counted_in_the_snapshot() {
    let (deps, _devices, _service) = worker_deps();
    let (handle, events, worker) = worker::spawn(deps, Policy::default()).expect("started");
    assert_eq!(handle.snapshot().dropped_events, 0);
    for _ in 0..3_000 {
        handle.send(EngineCommand::ToggleTranslation);
    }
    let start = Instant::now();
    while handle.snapshot().dropped_events == 0 && start.elapsed() < Duration::from_secs(5) {
        thread::sleep(BLOCK_DURATION);
    }
    let dropped = handle.snapshot().dropped_events;
    drop(events);
    drop(worker);
    assert!(dropped > 0, "no dropped event published");
}

/// A shell slow to read: events held when the engine stops still reach it
/// if it reads within the exit wait, and none counts as missed.
#[test]
fn held_events_go_out_when_the_engine_stops() {
    let (deps, _devices, _service) = worker_deps();
    let (handle, events, worker) = worker::spawn(deps, Policy::default()).expect("started");
    for _ in 0..150 {
        handle.send(EngineCommand::ToggleTranslation);
    }
    let reader = thread::spawn(move || {
        thread::sleep(Duration::from_millis(20));
        events.iter().count()
    });
    drop(worker);
    let received = reader.join().expect("reader");
    assert!(
        received > CHANNEL_CAPACITY,
        "{received} events: the backlog was not exercised"
    );
    assert_eq!(handle.snapshot().dropped_events, 0, "events lost");
}

/// A shell that never reads again: the engine stops after the short exit
/// wait, and the events it still held count as missed in the last snapshot.
#[test]
fn events_held_at_exit_are_counted_as_missed() {
    let (deps, _devices, _service) = worker_deps();
    let (handle, events, worker) = worker::spawn(deps, Policy::default()).expect("started");
    for _ in 0..3_000 {
        handle.send(EngineCommand::ToggleTranslation);
    }
    // Wait for the flood to be applied: the count stops moving.
    let start = Instant::now();
    let mut dropped = handle.snapshot().dropped_events;
    loop {
        thread::sleep(Duration::from_millis(100));
        let now = handle.snapshot().dropped_events;
        if (now == dropped && now > 0) || start.elapsed() > Duration::from_secs(5) {
            break;
        }
        dropped = now;
    }
    assert!(dropped > 0, "backlog overflowed");

    let stopping = Instant::now();
    drop(worker);
    let stop_time = stopping.elapsed();
    let missed = handle.snapshot().dropped_events - dropped;
    assert!(
        stop_time < Duration::from_millis(600),
        "stopped in {stop_time:?}"
    );
    assert!(
        missed >= BACKLOG_CAPACITY as u64,
        "{missed} events missed at exit, {BACKLOG_CAPACITY} were held"
    );
    assert_eq!(events.try_iter().count(), CHANNEL_CAPACITY);
}
