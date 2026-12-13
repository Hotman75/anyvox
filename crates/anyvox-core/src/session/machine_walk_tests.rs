//! Invariants checked over a long pseudo-random walk through every event.

use super::*;

/// Deterministic pseudo-random walk over every event: audio only ever goes
/// to the main session of a live phase, never in Dormant, Warm or Backoff.
#[test]
fn never_sends_outside_streaming() {
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move |bound: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % bound
    };
    let mut rig = Rig::new();
    let mut opened: Vec<SessionId> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..200_000 {
        rig.now += next(3_000);
        let pick = |n: u64| opened.get(n as usize).copied().unwrap_or(s(1));
        let recent = opened.len().saturating_sub(1 + next(3) as usize) as u64;
        let event = match next(14) {
            0 => MachineEvent::Enable,
            1 => MachineEvent::Disable,
            2 | 3 => MachineEvent::SpeechStarted,
            4 => MachineEvent::SpeechEnded,
            5 => MachineEvent::ConfigChanged,
            6 if next(20) == 0 => MachineEvent::Block(BlockCause::Budget),
            6 => MachineEvent::Unblock,
            7 | 8 => MachineEvent::SessionReady(pick(recent)),
            9 => MachineEvent::SessionClosed(
                pick(recent),
                [
                    CloseReason::Network,
                    CloseReason::Deadline,
                    CloseReason::Inactivity,
                    CloseReason::Protocol,
                ][next(4) as usize],
            ),
            10 => MachineEvent::GoAway(pick(recent), Duration::from_secs(50)),
            11 => MachineEvent::AudibleOutput(pick(recent)),
            12 => MachineEvent::RenewalSlotGranted,
            _ => MachineEvent::Tick,
        };
        for action in rig.send(event) {
            if let Action::Open(id) = action {
                opened.push(id);
            }
        }
        let state = rig.state();
        seen.insert(std::mem::discriminant(&state));
        let share = 1 + usize::from(rig.machine.slot == Slot::Held);
        assert!(
            rig.machine.sessions_in_use() <= share,
            "{} sessions in use in {state:?}",
            rig.machine.sessions_in_use()
        );
        match rig.machine.route() {
            SendRoute::Send(_) => assert!(
                matches!(state, SessionState::Streaming | SessionState::Renewing),
                "sending in {state:?}"
            ),
            SendRoute::Hold => assert!(
                matches!(state, SessionState::Connecting | SessionState::Backoff),
                "holding in {state:?}"
            ),
            SendRoute::Discard => {}
        }
    }
    assert_eq!(seen.len(), 9, "every state visited");
}
