//! Silence sent at real time to a replaced session while it finishes.
//!
//! Measured on the service (14/12/2026): it says only as much as it is
//! sent. A session replaced while its stream was open (renewal, language
//! change, `goAway`) would stop translating in the middle of its last
//! sentence if nothing more came. So, while the state machine drains it
//! ([`Machine::drain_feed`]), the supervisor sends it a chunk of silence
//! every 100 ms, never faster: a late poll catches up with two chunks at
//! most, then the pace starts again from there.
//!
//! [`Machine::drain_feed`]: crate::session::machine::Machine::drain_feed

use crate::audio::chunker::UplinkChunk;
use crate::audio::format::{UPLINK_CHUNK_DURATION, UPLINK_CHUNK_SAMPLES};
use crate::ports::clock::Timestamp;
use crate::session::id::SessionId;

/// A chunk of digital silence (100 ms at 16 kHz).
pub(crate) const SILENCE: UplinkChunk = [0; UPLINK_CHUNK_SAMPLES];

/// Most chunks sent at once when polls came late.
const MAX_CATCH_UP: u32 = 2;

/// Pace of the silence sent to the session being drained.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DrainFeed {
    session: Option<SessionId>,
    next_due: Option<Timestamp>,
}

impl DrainFeed {
    /// Chunks of silence due at `now` to `session`, the session being fed
    /// (`None` when there is none). A new session gets its first chunk at
    /// once, then one every 100 ms.
    pub fn due(&mut self, session: Option<SessionId>, now: Timestamp) -> u32 {
        if session != self.session {
            self.session = session;
            self.next_due = session.map(|_| now);
        }
        let Some(next_due) = self.next_due.as_mut() else {
            return 0;
        };
        let mut count = 0;
        while now >= *next_due {
            count += 1;
            *next_due = *next_due + UPLINK_CHUNK_DURATION;
            if count == MAX_CATCH_UP && now >= *next_due {
                // Far behind: no burst, the pace starts again from now.
                *next_due = now + UPLINK_CHUNK_DURATION;
                break;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::session::id::SessionIds;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn one_chunk_every_hundred_milliseconds() {
        let mut ids = SessionIds::default();
        let a = ids.next_id();
        let mut feed = DrainFeed::default();
        assert_eq!(feed.due(None, at(0)), 0);
        let sent: u32 = (0..100)
            .map(|i| feed.due(Some(a), at(1_000 + i * 10)))
            .sum();
        // From 1,000 to 1,990 ms: chunks due at 1,000, 1,100 ... 1,900.
        assert_eq!(sent, 10);
    }

    #[test]
    fn a_late_poll_sends_no_burst() {
        let mut ids = SessionIds::default();
        let a = ids.next_id();
        let mut feed = DrainFeed::default();
        assert_eq!(feed.due(Some(a), at(0)), 1);
        assert_eq!(feed.due(Some(a), at(1_000)), MAX_CATCH_UP);
        assert_eq!(feed.due(Some(a), at(1_050)), 0);
        assert_eq!(feed.due(Some(a), at(1_100)), 1);
    }

    #[test]
    fn a_new_session_starts_its_own_pace() {
        let mut ids = SessionIds::default();
        let (a, b) = (ids.next_id(), ids.next_id());
        let mut feed = DrainFeed::default();
        assert_eq!(feed.due(Some(a), at(0)), 1);
        assert_eq!(feed.due(None, at(50)), 0);
        assert_eq!(feed.due(Some(b), at(60)), 1);
        assert_eq!(feed.due(Some(b), at(100)), 0);
        assert_eq!(feed.due(Some(b), at(160)), 1);
    }
}
