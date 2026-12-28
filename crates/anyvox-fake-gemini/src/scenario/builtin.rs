//! Built-in scenarios, one per situation the client must handle.

use std::time::Duration;

use crate::behavior::faults::{
    Fault, HandshakeBehavior, REASON_CONFIG_REFUSED, REASON_INVALID_KEY, REASON_QUOTA,
    REASON_UNKNOWN_MODEL, SetupBehavior, TimedFault,
};
use crate::behavior::goaway::GoAwayBehavior;
use crate::behavior::idle::IdleBehavior;
use crate::behavior::pacing::Pacing;
use crate::behavior::translate::TranslateBehavior;
use crate::scenario::{Recording, Scenario};

impl Scenario {
    /// Normal flow: immediate `setupComplete`, real-time output, usage every
    /// second of input, spontaneous resumption updates.
    pub fn normal() -> Self {
        Self {
            handshake: HandshakeBehavior::Accept,
            setup: SetupBehavior::Complete {
                latency: Duration::ZERO,
            },
            translate: TranslateBehavior::default(),
            goaway: None,
            idle: None,
            fault: None,
            text_frames: false,
            replay: None,
        }
    }

    /// Normal flow, with the transcriptions of both languages.
    pub fn transcribed() -> Self {
        let mut scenario = Self::normal();
        scenario.translate.transcriptions = true;
        scenario
    }

    /// Output sent in bursts of `blocks` blocks at once.
    pub fn bursts(blocks: usize) -> Self {
        let mut scenario = Self::normal();
        scenario.translate.pacing.burst_blocks = blocks;
        scenario
    }

    /// Each output block delayed by a random 0..=`max` (same seed, same
    /// delays); blocks stay in order.
    pub fn jitter(max: Duration) -> Self {
        let mut scenario = Self::normal();
        scenario.translate.pacing.jitter = max;
        scenario
    }

    /// Like [`Scenario::jitter`], with the seed chosen.
    pub fn jitter_seeded(max: Duration, seed: u64) -> Self {
        let mut scenario = Self::jitter(max);
        scenario.translate.pacing.seed = seed;
        scenario
    }

    /// `goAway` with the observed timing, then `1008` if the client stays.
    pub fn goaway_then_cut() -> Self {
        Self {
            goaway: Some(GoAwayBehavior::observed()),
            ..Self::normal()
        }
    }

    /// Setup refused with `1007` (configuration).
    pub fn config_refused() -> Self {
        Self {
            setup: SetupBehavior::Fail(Fault::close(1007, REASON_CONFIG_REFUSED)),
            ..Self::normal()
        }
    }

    /// Model refused with the observed `1008` closure (renamed or retired).
    pub fn unknown_model() -> Self {
        Self {
            setup: SetupBehavior::Fail(Fault::close(1008, REASON_UNKNOWN_MODEL)),
            ..Self::normal()
        }
    }

    /// Every key refused with the observed `1007` closure, whatever it is.
    pub fn invalid_key() -> Self {
        Self {
            setup: SetupBehavior::Fail(Fault::close(1007, REASON_INVALID_KEY)),
            ..Self::normal()
        }
    }

    /// Quota exhausted: `1011` at setup (documented code, placeholder text).
    pub fn quota() -> Self {
        Self {
            setup: SetupBehavior::Fail(Fault::close(1011, REASON_QUOTA)),
            ..Self::normal()
        }
    }

    /// Connection dropped without a close frame `after` setup.
    pub fn abrupt_drop(after: Duration) -> Self {
        Self {
            fault: Some(TimedFault {
                after,
                fault: Fault::Drop,
            }),
            ..Self::normal()
        }
    }

    /// Server silent and no longer reading `after` setup, connection left
    /// open (a half-dead peer).
    pub fn stalled(after: Duration) -> Self {
        Self {
            fault: Some(TimedFault {
                after,
                fault: Fault::Stall,
            }),
            ..Self::normal()
        }
    }

    /// `latency` before `setupComplete` and between input and output.
    pub fn latency(latency: Duration) -> Self {
        let mut scenario = Self::normal();
        scenario.setup = SetupBehavior::Complete { latency };
        scenario.translate.pacing = Pacing {
            latency,
            ..Pacing::default()
        };
        scenario
    }

    /// Upgrade accepted, `setup` never answered.
    pub fn no_response() -> Self {
        Self {
            setup: SetupBehavior::Ignore,
            ..Self::normal()
        }
    }

    /// Endless blocks of zeros after `audioStreamEnd` (observed).
    pub fn zeros_after_stream_end() -> Self {
        let mut scenario = Self::normal();
        scenario.translate.zero_tail = true;
        scenario
    }

    /// `1008` after the documented 120 s without input.
    pub fn idle_timeout() -> Self {
        Self {
            idle: Some(IdleBehavior::documented()),
            ..Self::normal()
        }
    }

    /// HTTP upgrade refused with `status`.
    pub fn handshake_rejected(status: u16) -> Self {
        Self {
            handshake: HandshakeBehavior::Reject { status },
            ..Self::normal()
        }
    }

    /// Replays `recording` after the client's `setup`.
    pub fn replay(recording: Recording) -> Self {
        Self {
            replay: Some(recording),
            ..Self::normal()
        }
    }
}
