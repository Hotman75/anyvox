//! Bounded delivery of engine events to the shell.
//!
//! The engine thread never blocks on, nor grows memory for, a listener that
//! has stopped reading. The channel holds [`CHANNEL_CAPACITY`] events. When
//! it is full:
//! - level frames ([`EngineEvent::Levels`]) are dropped: the next frame
//!   replaces them anyway; so are sound trace batches
//!   ([`EngineEvent::Envelope`]): their windows stay empty on screen;
//! - every other event (state, errors, measurements) waits in a backlog of
//!   at most [`BACKLOG_CAPACITY`] events, sent first as soon as the channel
//!   has room again, in order. If even the backlog is full, its oldest event
//!   is dropped: the published snapshot stays the reference.
//!
//! Once the receiver is gone, events are discarded. The count of dropped
//! events is published in the snapshot by the engine thread; events still
//! held when the thread ends count as dropped ([`EventOutbox::abandon`]).

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};

use crate::api::event::EngineEvent;

/// Events the channel holds before the outbox starts dropping or holding.
pub const CHANNEL_CAPACITY: usize = 256;
/// State events kept while the channel is full.
pub const BACKLOG_CAPACITY: usize = 1024;

/// Sending side of the engine event channel.
#[derive(Debug)]
pub struct EventOutbox {
    sender: SyncSender<EngineEvent>,
    backlog: VecDeque<EngineEvent>,
    closed: bool,
    dropped: u64,
    dropped_changed: bool,
}

impl EventOutbox {
    /// A bounded channel: the outbox for the engine thread and the receiver
    /// for the shell.
    pub fn channel() -> (Self, Receiver<EngineEvent>) {
        let (sender, receiver) = mpsc::sync_channel(CHANNEL_CAPACITY);
        let outbox = Self {
            sender,
            backlog: VecDeque::new(),
            closed: false,
            dropped: 0,
            dropped_changed: false,
        };
        (outbox, receiver)
    }

    /// Delivers `event`, or holds or drops it as described in the module
    /// documentation. Never blocks.
    pub fn send(&mut self, event: EngineEvent) {
        if self.closed {
            return;
        }
        self.flush();
        if self.backlog.is_empty() {
            match self.sender.try_send(event) {
                Ok(()) => {}
                Err(TrySendError::Full(event)) => self.hold(event),
                Err(TrySendError::Disconnected(_)) => self.close(),
            }
        } else {
            self.hold(event);
        }
    }

    /// Sends what the backlog holds while the channel has room.
    pub fn flush(&mut self) {
        while let Some(event) = self.backlog.pop_front() {
            match self.sender.try_send(event) {
                Ok(()) => {}
                Err(TrySendError::Full(event)) => {
                    self.backlog.push_front(event);
                    return;
                }
                Err(TrySendError::Disconnected(_)) => {
                    self.close();
                    return;
                }
            }
        }
    }

    /// Events dropped so far (level frames and backlog overflow).
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Whether [`EventOutbox::dropped`] changed since the last call.
    pub fn take_dropped_changed(&mut self) -> bool {
        std::mem::take(&mut self.dropped_changed)
    }

    /// Events waiting for room in the channel.
    pub fn backlog_len(&self) -> usize {
        self.backlog.len()
    }

    /// Gives up on the events still held (the thread is ending): they count
    /// as dropped.
    pub fn abandon(&mut self) {
        if self.backlog.is_empty() {
            return;
        }
        let held = u64::try_from(self.backlog.len()).unwrap_or(u64::MAX);
        self.dropped = self.dropped.saturating_add(held);
        self.dropped_changed = true;
        self.backlog.clear();
    }

    fn hold(&mut self, event: EngineEvent) {
        if matches!(event, EngineEvent::Levels(_) | EngineEvent::Envelope { .. }) {
            self.count_dropped();
            return;
        }
        if self.backlog.len() >= BACKLOG_CAPACITY {
            self.backlog.pop_front();
            self.count_dropped();
        }
        self.backlog.push_back(event);
    }

    fn count_dropped(&mut self) {
        self.dropped = self.dropped.saturating_add(1);
        self.dropped_changed = true;
    }

    fn close(&mut self) {
        self.closed = true;
        self.backlog.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::levels::LevelsFrame;

    fn level() -> EngineEvent {
        EngineEvent::Levels(LevelsFrame::default())
    }

    fn state(on: bool) -> EngineEvent {
        EngineEvent::TranslationEnabledChanged(on)
    }

    #[test]
    fn levels_are_dropped_when_the_channel_is_full() {
        let (mut outbox, receiver) = EventOutbox::channel();
        for _ in 0..CHANNEL_CAPACITY + 10 {
            outbox.send(level());
        }
        assert_eq!(outbox.dropped(), 10);
        assert!(outbox.take_dropped_changed());
        assert!(!outbox.take_dropped_changed());
        assert_eq!(outbox.backlog_len(), 0);
        assert_eq!(receiver.try_iter().count(), CHANNEL_CAPACITY);
    }

    #[test]
    fn envelopes_are_dropped_when_the_channel_is_full() {
        let (mut outbox, receiver) = EventOutbox::channel();
        for _ in 0..CHANNEL_CAPACITY + 3 {
            outbox.send(EngineEvent::Envelope {
                direction: crate::config::direction::Direction::Inbound,
                batch: crate::api::envelope::EnvelopeBatch::default(),
            });
        }
        assert_eq!(outbox.dropped(), 3);
        assert_eq!(outbox.backlog_len(), 0);
        assert_eq!(receiver.try_iter().count(), CHANNEL_CAPACITY);
    }

    #[test]
    fn state_events_wait_and_keep_their_order() {
        let (mut outbox, receiver) = EventOutbox::channel();
        for _ in 0..CHANNEL_CAPACITY {
            outbox.send(level());
        }
        outbox.send(state(true));
        outbox.send(level());
        outbox.send(state(false));
        assert_eq!(outbox.backlog_len(), 2);
        assert_eq!(outbox.dropped(), 1);

        assert_eq!(receiver.try_iter().count(), CHANNEL_CAPACITY);
        outbox.flush();
        let rest: Vec<_> = receiver.try_iter().collect();
        assert_eq!(rest, vec![state(true), state(false)]);
    }

    #[test]
    fn the_backlog_is_bounded() {
        let (mut outbox, receiver) = EventOutbox::channel();
        for i in 0..CHANNEL_CAPACITY + BACKLOG_CAPACITY + 5 {
            outbox.send(state(i % 2 == 0));
        }
        assert_eq!(outbox.backlog_len(), BACKLOG_CAPACITY);
        assert_eq!(outbox.dropped(), 5);
        drop(receiver);
        outbox.send(state(true));
        assert_eq!(outbox.backlog_len(), 0, "nobody listens any more");
    }

    #[test]
    fn abandoned_events_count_as_dropped() {
        let (mut outbox, receiver) = EventOutbox::channel();
        for _ in 0..CHANNEL_CAPACITY + 7 {
            outbox.send(state(true));
        }
        outbox.take_dropped_changed();
        outbox.abandon();
        assert_eq!(outbox.dropped(), 7);
        assert!(outbox.take_dropped_changed());
        assert_eq!(outbox.backlog_len(), 0);
        assert_eq!(receiver.try_iter().count(), CHANNEL_CAPACITY);
        outbox.abandon();
        assert_eq!(outbox.dropped(), 7, "nothing left to abandon");
    }

    #[test]
    fn the_dropped_count_saturates() {
        let (mut outbox, _receiver) = EventOutbox::channel();
        outbox.dropped = u64::MAX;
        outbox.count_dropped();
        assert_eq!(outbox.dropped(), u64::MAX);
    }
}
