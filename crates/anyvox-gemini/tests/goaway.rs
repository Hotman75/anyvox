//! `goAway`: announced with its delay, then the deadline closure.

mod common;

use std::time::Duration;

use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_fake_gemini::{Scenario, TimeScale, fixtures};
use common::*;

fn goaway_then_close(events: &[SessionEvent]) -> (Vec<Duration>, Option<&SessionEvent>) {
    let goaways = events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::GoAway { time_left } => Some(*time_left),
            _ => None,
        })
        .collect();
    (goaways, events.last())
}

#[test]
fn simulated_goaway_then_deadline() {
    let harness = Harness::start(Scenario::goaway_then_cut(), TimeScale::accelerated(1_000.0));
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    session.ready();
    let events = session.until_closed();
    let (goaways, last) = goaway_then_close(&events);
    assert_eq!(goaways, vec![Duration::from_secs(50)]);
    assert_eq!(last, Some(&SessionEvent::Closed(CloseReason::Deadline)));
}

#[test]
fn recorded_goaway_then_deadline() {
    let recording = fixtures::load(fixtures::GOAWAY);
    let harness = Harness::start(Scenario::replay(recording), TimeScale::accelerated(2_000.0));
    let mut session = harness.open(MemorySecrets::with_key(KEY));
    session.ready();
    let events = session.until_closed();
    let (goaways, last) = goaway_then_close(&events);
    assert_eq!(goaways, vec![Duration::from_secs(50)]);
    assert_eq!(last, Some(&SessionEvent::Closed(CloseReason::Deadline)));
}
