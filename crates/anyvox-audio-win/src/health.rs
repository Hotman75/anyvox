//! Stream health shared between an audio thread and its owner, without
//! locks.

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::stream_health::{StreamHealth, StreamState};

const STARTING: u8 = 0;
const RUNNING: u8 = 1;
const RECOVERING: u8 = 2;
/// `FAILED + i` encodes `Failed(ErrorCode::ALL[i])`.
const FAILED: u8 = 3;

/// Lock-free [`StreamHealth`].
#[derive(Debug, Default)]
pub(crate) struct SharedHealth {
    state: AtomicU8,
    glitched: AtomicU64,
}

impl SharedHealth {
    /// Records the current state.
    pub(crate) fn set(&self, state: StreamState) {
        self.state.store(encode(state), Ordering::Release);
    }

    /// Adds samples lost to an overflow or replaced by silence.
    pub(crate) fn add_glitches(&self, samples: usize) {
        if samples > 0 {
            self.glitched.fetch_add(samples as u64, Ordering::Relaxed);
        }
    }

    /// Current snapshot.
    pub(crate) fn snapshot(&self) -> StreamHealth {
        StreamHealth {
            state: decode(self.state.load(Ordering::Acquire)),
            glitched_samples: self.glitched.load(Ordering::Relaxed),
        }
    }
}

fn encode(state: StreamState) -> u8 {
    match state {
        StreamState::Starting => STARTING,
        StreamState::Running => RUNNING,
        StreamState::Recovering => RECOVERING,
        StreamState::Failed(code) => {
            let index = ErrorCode::ALL
                .iter()
                .position(|known| *known == code)
                .unwrap_or(ErrorCode::ALL.len() - 1);
            FAILED + index as u8
        }
    }
}

fn decode(raw: u8) -> StreamState {
    match raw {
        STARTING => StreamState::Starting,
        RUNNING => StreamState::Running,
        RECOVERING => StreamState::Recovering,
        failed => {
            let index = usize::from(failed - FAILED);
            StreamState::Failed(
                ErrorCode::ALL
                    .get(index)
                    .copied()
                    .unwrap_or(ErrorCode::Internal),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_round_trips() {
        let mut states = vec![
            StreamState::Starting,
            StreamState::Running,
            StreamState::Recovering,
        ];
        states.extend(ErrorCode::ALL.iter().map(|code| StreamState::Failed(*code)));
        for state in states {
            assert_eq!(decode(encode(state)), state);
        }
    }

    #[test]
    fn counts_glitches() {
        let health = SharedHealth::default();
        health.add_glitches(10);
        health.add_glitches(0);
        health.set(StreamState::Running);
        let snapshot = health.snapshot();
        assert_eq!(snapshot.glitched_samples, 10);
        assert_eq!(snapshot.state, StreamState::Running);
    }
}
