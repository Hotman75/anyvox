//! Sessions asked to close whose closure is not confirmed yet.
//!
//! Closing a connection takes time: until the session reports its end, it
//! still counts towards the sessions open at once. A session whose end never
//! comes is forgotten after a while, so a faulty adapter cannot hold the
//! count forever.

use std::time::Duration;

use crate::ports::clock::Timestamp;
use crate::session::id::SessionId;

/// Sessions closing, with the instant each was asked to close.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Closing {
    sessions: Vec<(SessionId, Timestamp)>,
}

impl Closing {
    /// `session` was asked to close at `now`.
    pub fn add(&mut self, session: SessionId, now: Timestamp) {
        if !self.contains(session) {
            self.sessions.push((session, now));
        }
    }

    /// `session` reported its end; returns whether it was closing.
    pub fn confirm(&mut self, session: SessionId) -> bool {
        let before = self.sessions.len();
        self.sessions.retain(|(id, _)| *id != session);
        self.sessions.len() != before
    }

    /// Forgets the sessions asked to close `timeout` ago or more.
    pub fn expire(&mut self, now: Timestamp, timeout: Duration) {
        self.sessions.retain(|(_, since)| now < *since + timeout);
    }

    /// Whether `session` is closing.
    pub fn contains(&self, session: SessionId) -> bool {
        self.sessions.iter().any(|(id, _)| *id == session)
    }

    /// Sessions closing.
    pub fn len(&self) -> usize {
        self.sessions.len()
    }

    /// Whether no session is closing.
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::id::SessionIds;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn counts_until_confirmed_or_expired() {
        let mut ids = SessionIds::default();
        let (a, b) = (ids.next_id(), ids.next_id());
        let mut closing = Closing::default();
        closing.add(a, at(0));
        closing.add(a, at(50));
        closing.add(b, at(100));
        assert_eq!(closing.len(), 2);
        assert!(closing.confirm(a));
        assert!(!closing.confirm(a));
        assert!(closing.contains(b));
        closing.expire(at(5_099), Duration::from_secs(5));
        assert!(closing.contains(b));
        closing.expire(at(5_100), Duration::from_secs(5));
        assert!(closing.is_empty());
    }
}
