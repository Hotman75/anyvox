//! Transition table of [`Machine`], one test per row family.

use std::time::Duration;

use super::*;
use crate::error::ErrorCode;
use crate::session::close_reason::CloseReason;

const MIN: u64 = 60_000;
/// Default configuration debounce, in ms.
const DEBOUNCE: u64 = 400;

fn at(ms: u64) -> Timestamp {
    Timestamp::from_origin(Duration::from_millis(ms))
}

/// Session ids in opening order (S1, S2, ...).
fn s(n: u64) -> SessionId {
    let mut ids = SessionIds::default();
    let mut id = ids.next_id();
    for _ in 1..n {
        id = ids.next_id();
    }
    id
}

struct Rig {
    machine: Machine,
    now: u64,
}

impl Rig {
    fn new() -> Self {
        Self {
            machine: Machine::new(Policy::default()),
            now: 0,
        }
    }

    fn send(&mut self, event: MachineEvent) -> Vec<Action> {
        self.machine.handle(event, at(self.now))
    }

    fn at(&mut self, ms: u64, event: MachineEvent) -> Vec<Action> {
        self.now = ms;
        self.send(event)
    }

    /// Ticks every 100 ms up to `ms` included, collecting actions.
    fn tick_to(&mut self, ms: u64) -> Vec<Action> {
        let mut all = Vec::new();
        while self.now < ms {
            self.now = (self.now + 100).min(ms);
            all.extend(self.send(MachineEvent::Tick));
        }
        all
    }

    fn state(&self) -> SessionState {
        self.machine.state()
    }

    /// Changes the configuration and ticks until the change takes effect.
    fn config_changed(&mut self) -> Vec<Action> {
        let mut all = self.send(MachineEvent::ConfigChanged);
        let due = self.now + DEBOUNCE;
        all.extend(self.tick_to(due));
        all
    }

    /// The service confirms the closure of `session`.
    fn closed(&mut self, session: SessionId) -> Vec<Action> {
        self.send(MachineEvent::SessionClosed(session, CloseReason::Local))
    }

    /// Enabled, speaking, S1 ready at `now`.
    fn streaming() -> Self {
        let mut rig = Self::new();
        rig.send(MachineEvent::Enable);
        rig.send(MachineEvent::SpeechStarted);
        rig.send(MachineEvent::SessionReady(s(1)));
        // The engine reports the held audio sent as soon as its queue is empty.
        rig.send(MachineEvent::HeldAudioSent);
        assert_eq!(rig.state(), SessionState::Streaming);
        rig
    }
}

fn has(actions: &[Action], action: Action) -> bool {
    actions.contains(&action)
}

#[path = "machine_opening_tests.rs"]
mod opening;

#[path = "machine_live_tests.rs"]
mod live_session;

#[path = "machine_block_tests.rs"]
mod blocks;

#[path = "machine_renewal_tests.rs"]
mod renewals;

#[path = "machine_walk_tests.rs"]
mod walk;

#[path = "machine_pause_tests.rs"]
mod pause;

#[path = "machine_limits_tests.rs"]
mod limits;

#[path = "machine_tail_tests.rs"]
mod tail;

#[path = "machine_quota_tests.rs"]
mod quota;

#[path = "machine_continuous_tests.rs"]
mod continuous;

#[path = "machine_hold_tests.rs"]
mod hold;

#[path = "machine_hold_service_tests.rs"]
mod hold_service;
