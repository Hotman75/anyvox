//! Processing thread running the engine on its own 10 ms cadence.
//!
//! Commands are applied as soon as they arrive (the thread waits on the
//! command channel until the next tick is due), so the translation switch
//! takes effect within one block. At most [`COMMANDS_PER_WAKE`] commands are
//! applied in a row; then the tick runs if it is due, so a shell flooding
//! the engine with commands cannot stop the audio. After every command and
//! tick the worker publishes the snapshot if it changed and forwards the
//! events through a bounded channel ([`EventOutbox`]): a listener that stops
//! reading loses level frames, never blocks the engine nor grows its memory.
//! The count of events it missed is published in the snapshot. Before the
//! thread ends, held events get a short while to go out; those still held
//! then are counted as missed in the last snapshot.

use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::api::command::EngineCommand;
use crate::api::event::EngineEvent;
use crate::api::snapshot::EngineSnapshot;
use crate::audio::format::BLOCK_DURATION;
use crate::engine::engine::{Engine, EngineDeps};
use crate::engine::event_outbox::EventOutbox;
use crate::engine::handle::EngineHandle;
use crate::session::policy::Policy;

/// Commands applied in a row before the worker checks whether a tick is due.
pub const COMMANDS_PER_WAKE: usize = 16;

/// Longest wait for room in the event channel before the thread ends.
const EXIT_FLUSH_WAIT: Duration = Duration::from_millis(100);

/// Keeps the engine thread alive; dropping it shuts the engine down and
/// waits for the thread.
#[derive(Debug)]
pub struct EngineWorker {
    commands: Sender<EngineCommand>,
    thread: Option<JoinHandle<()>>,
}

/// Starts the engine on its own thread. The engine is built on that thread
/// (streams are opened there); this returns once its first snapshot is
/// published.
pub fn spawn(
    deps: EngineDeps,
    policy: Policy,
) -> io::Result<(EngineHandle, Receiver<EngineEvent>, EngineWorker)> {
    spawn_prepared(deps, policy, || ())
}

/// Like [`spawn`], `prepare` running first on the engine's thread: what it
/// returns (a raised priority, for instance) is kept until that thread ends.
pub fn spawn_prepared<G>(
    deps: EngineDeps,
    policy: Policy,
    prepare: impl FnOnce() -> G + Send + 'static,
) -> io::Result<(EngineHandle, Receiver<EngineEvent>, EngineWorker)> {
    let (command_tx, command_rx) = mpsc::channel();
    let (mut outbox, event_rx) = EventOutbox::channel();
    let snapshot = Arc::new(Mutex::new(EngineSnapshot::default()));
    let (started_tx, started_rx) = mpsc::channel();
    let shared = Arc::clone(&snapshot);
    let thread = thread::Builder::new()
        .name("anyvox-engine".to_owned())
        .spawn(move || {
            let _prepared = prepare();
            let mut engine = Engine::new(deps, policy);
            publish(&mut engine, &shared, &mut outbox);
            // The caller may have given up waiting; the engine runs anyway.
            let _ = started_tx.send(());
            run(&mut engine, &command_rx, &shared, &mut outbox);
            flush_on_exit(&mut outbox, &shared);
        })?;
    if started_rx.recv().is_err() {
        // The thread died while building the engine.
        let _ = thread.join();
        return Err(io::Error::other("engine thread stopped"));
    }
    let handle = EngineHandle::new(command_tx.clone(), snapshot);
    let worker = EngineWorker {
        commands: command_tx,
        thread: Some(thread),
    };
    Ok((handle, event_rx, worker))
}

fn run(
    engine: &mut Engine,
    commands: &Receiver<EngineCommand>,
    snapshot: &Mutex<EngineSnapshot>,
    events: &mut EventOutbox,
) {
    let mut next_tick = Instant::now() + BLOCK_DURATION;
    loop {
        let wait = next_tick.saturating_duration_since(Instant::now());
        match commands.recv_timeout(wait) {
            Ok(command) => {
                let queued = commands.try_iter().take(COMMANDS_PER_WAKE - 1);
                for command in std::iter::once(command).chain(queued) {
                    engine.handle(command);
                    publish(engine, snapshot, events);
                    if engine.is_shut_down() {
                        return;
                    }
                }
                if Instant::now() < next_tick {
                    continue;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                engine.handle(EngineCommand::Shutdown);
                publish(engine, snapshot, events);
                return;
            }
        }
        engine.tick();
        publish(engine, snapshot, events);
        let now = Instant::now();
        next_tick += BLOCK_DURATION;
        if next_tick < now {
            // Fell behind (the engine catches up on its own): do not burst.
            next_tick = now + BLOCK_DURATION;
        }
    }
}

fn publish(engine: &mut Engine, snapshot: &Mutex<EngineSnapshot>, events: &mut EventOutbox) {
    if engine.take_snapshot_changed() {
        let mut published = engine.snapshot().clone();
        published.dropped_events = events.dropped();
        *snapshot.lock().unwrap_or_else(PoisonError::into_inner) = published;
    }
    events.flush();
    while let Some(event) = engine.next_event() {
        // Nobody listening is not an error: the snapshot stays current.
        events.send(event);
    }
    if events.take_dropped_changed() {
        snapshot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dropped_events = events.dropped();
    }
    engine.send_replies();
}

/// Gives the events still held a short while to go out, then counts those
/// left as missed in the snapshot.
fn flush_on_exit(events: &mut EventOutbox, snapshot: &Mutex<EngineSnapshot>) {
    let deadline = Instant::now() + EXIT_FLUSH_WAIT;
    events.flush();
    while events.backlog_len() > 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(1));
        events.flush();
    }
    events.abandon();
    if events.take_dropped_changed() {
        snapshot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dropped_events = events.dropped();
    }
}

impl Drop for EngineWorker {
    fn drop(&mut self) {
        let _ = self.commands.send(EngineCommand::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
