//! In-memory translation connector and sessions scripted by the test.

use std::collections::VecDeque;
use std::fmt;

use anyvox_core::ports::clock::{Clock, Timestamp};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::translation::{
    SendError, SessionConfig, SessionEvent, SessionPair, SessionRx, SessionTx, TranslationConnector,
};
use anyvox_core::session::close_reason::CloseReason;

use crate::fake_clock::FakeClock;
use crate::shared::Shared;

/// What a newly opened fake session does on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenBehavior {
    /// Stays opening until the test emits [`SessionEvent::Ready`].
    #[default]
    Pending,
    /// Emits [`SessionEvent::Ready`] at once.
    Ready,
    /// Emits [`SessionEvent::Closed`] with this reason at once.
    Fail(CloseReason),
}

/// One chunk sent by the client, stamped with the fake clock.
#[derive(Clone, PartialEq, Eq)]
pub struct SentChunk {
    /// When it was sent.
    pub at: Timestamp,
    /// PCM16 samples sent.
    pub samples: Vec<i16>,
}

impl fmt::Debug for SentChunk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SentChunk")
            .field("at", &self.at)
            .field("samples", &self.samples.len())
            .finish()
    }
}

#[derive(Debug)]
struct SessionState {
    config: SessionConfig,
    clock: FakeClock,
    ready: bool,
    closed: bool,
    closed_by_client: bool,
    /// A close asked by the client completes only when the test says so
    /// ([`FakeSessionControl::finish_close`]).
    slow_close: bool,
    sent: Vec<SentChunk>,
    /// Index in `sent` of the oldest chunk the test has not taken yet.
    pending_from: usize,
    /// Most chunks left pending before sends fail with [`SendError::Full`].
    capacity: Option<usize>,
    stream_ends: Vec<Timestamp>,
    /// Calls to `end_audio_stream`, refused ones included.
    end_attempts: usize,
    events: VecDeque<SessionEvent>,
    notify: Option<Notify>,
    dropped_audio: u64,
}

impl SessionState {
    /// Queues `event` unless the session is closed; returns whether it was
    /// accepted and the callback to run once the lock is released.
    fn push_event(&mut self, event: SessionEvent) -> (bool, Option<Notify>) {
        if self.closed {
            return (false, None);
        }
        match event {
            SessionEvent::Ready => self.ready = true,
            SessionEvent::Closed(_) => self.closed = true,
            _ => {}
        }
        self.events.push_back(event);
        (true, self.notify.clone())
    }
}

#[derive(Debug, Default)]
struct ConnectorState {
    behavior: OpenBehavior,
    queued_behaviors: VecDeque<OpenBehavior>,
    send_capacity: Option<usize>,
    slow_close: bool,
    clock: FakeClock,
    sessions: Vec<FakeSessionControl>,
}

/// [`TranslationConnector`] that records every session it opens.
#[derive(Debug)]
pub struct FakeConnector {
    shared: Shared<ConnectorState>,
}

/// Test-side control of a [`FakeConnector`].
#[derive(Clone, Debug)]
pub struct FakeConnectorHandle {
    shared: Shared<ConnectorState>,
}

/// Test-side control of one fake session.
#[derive(Clone, Debug)]
pub struct FakeSessionControl {
    shared: Shared<SessionState>,
}

struct FakeTx {
    shared: Shared<SessionState>,
}

struct FakeRx {
    shared: Shared<SessionState>,
}

impl FakeConnector {
    /// A connector whose sessions start [`OpenBehavior::Pending`], accept
    /// any number of chunks and stamp them with a clock of their own.
    pub fn new() -> (Self, FakeConnectorHandle) {
        Self::with_clock(FakeClock::new())
    }

    /// Like [`FakeConnector::new`], but sent chunks are stamped with `clock`.
    pub fn with_clock(clock: FakeClock) -> (Self, FakeConnectorHandle) {
        let shared = Shared::new(ConnectorState {
            clock,
            ..ConnectorState::default()
        });
        (
            Self {
                shared: shared.clone(),
            },
            FakeConnectorHandle { shared },
        )
    }
}

impl TranslationConnector for FakeConnector {
    fn open(&self, config: &SessionConfig) -> SessionPair {
        let mut connector = self.shared.lock();
        let behavior = connector
            .queued_behaviors
            .pop_front()
            .unwrap_or(connector.behavior);
        let mut state = SessionState {
            config: config.clone(),
            clock: connector.clock.clone(),
            ready: false,
            closed: false,
            closed_by_client: false,
            slow_close: connector.slow_close,
            sent: Vec::new(),
            pending_from: 0,
            capacity: connector.send_capacity,
            stream_ends: Vec::new(),
            end_attempts: 0,
            events: VecDeque::new(),
            notify: None,
            dropped_audio: 0,
        };
        match behavior {
            OpenBehavior::Pending => {}
            OpenBehavior::Ready => {
                state.push_event(SessionEvent::Ready);
            }
            OpenBehavior::Fail(reason) => {
                state.push_event(SessionEvent::Closed(reason));
            }
        }
        let shared = Shared::new(state);
        connector.sessions.push(FakeSessionControl {
            shared: shared.clone(),
        });
        SessionPair {
            tx: Box::new(FakeTx {
                shared: shared.clone(),
            }),
            rx: Box::new(FakeRx { shared }),
        }
    }
}

impl FakeConnectorHandle {
    /// Sets what sessions opened from now on do by themselves, once the
    /// queued behaviors are used up.
    pub fn set_open_behavior(&self, behavior: OpenBehavior) {
        self.shared.lock().behavior = behavior;
    }

    /// Queues behaviors for the next opens, one per open, before falling back
    /// to the one set by [`FakeConnectorHandle::set_open_behavior`].
    pub fn queue_open_behaviors(&self, behaviors: impl IntoIterator<Item = OpenBehavior>) {
        self.shared.lock().queued_behaviors.extend(behaviors);
    }

    /// Sets how many chunks sessions opened from now on hold before
    /// [`SendError::Full`]; `None` means no limit.
    pub fn set_send_capacity(&self, capacity: Option<usize>) {
        self.shared.lock().send_capacity = capacity;
    }

    /// Whether closes asked by the client on sessions opened from now on
    /// take time, as a real connection's closing handshake does: such a
    /// session stays open (and counted by [`FakeConnectorHandle::open_now`])
    /// until [`FakeSessionControl::finish_close`].
    pub fn set_slow_close(&self, slow: bool) {
        self.shared.lock().slow_close = slow;
    }

    /// Completes every close the client asked for and still pending;
    /// returns how many.
    pub fn finish_closes(&self) -> usize {
        self.sessions().iter().filter(|s| s.finish_close()).count()
    }

    /// Every session opened so far, oldest first.
    pub fn sessions(&self) -> Vec<FakeSessionControl> {
        self.shared.lock().sessions.clone()
    }

    /// Number of sessions opened so far.
    pub fn opened(&self) -> usize {
        self.shared.lock().sessions.len()
    }

    /// Number of sessions not closed yet.
    pub fn open_now(&self) -> usize {
        self.sessions().iter().filter(|s| !s.is_closed()).count()
    }

    /// Most recently opened session.
    pub fn last(&self) -> Option<FakeSessionControl> {
        self.shared.lock().sessions.last().cloned()
    }
}

impl FakeSessionControl {
    /// Configuration the session was opened with.
    pub fn config(&self) -> SessionConfig {
        self.shared.lock().config.clone()
    }

    /// Delivers `event` to the receiving half, as the service would. Returns
    /// `false` (and drops the event) once the session is closed.
    pub fn emit(&self, event: SessionEvent) -> bool {
        let (accepted, notify) = self.shared.lock().push_event(event);
        if let Some(notify) = notify {
            notify.notify();
        }
        accepted
    }

    /// Chunks sent by the client, in order.
    pub fn sent_chunks(&self) -> Vec<Vec<i16>> {
        let state = self.shared.lock();
        state.sent.iter().map(|c| c.samples.clone()).collect()
    }

    /// All samples sent by the client, concatenated.
    pub fn sent_samples(&self) -> Vec<i16> {
        let state = self.shared.lock();
        state
            .sent
            .iter()
            .flat_map(|c| c.samples.iter().copied())
            .collect()
    }

    /// Chunks sent by the client, in order, with their send time.
    pub fn sent_log(&self) -> Vec<SentChunk> {
        self.shared.lock().sent.clone()
    }

    /// Number of chunks sent and not taken by the test yet.
    pub fn pending(&self) -> usize {
        let state = self.shared.lock();
        state.sent.len() - state.pending_from
    }

    /// Takes the pending chunks, as the network would, freeing room for
    /// further sends; they stay in [`FakeSessionControl::sent_log`].
    pub fn take_pending(&self) -> Vec<SentChunk> {
        let mut state = self.shared.lock();
        let taken = state.sent[state.pending_from..].to_vec();
        state.pending_from = state.sent.len();
        taken
    }

    /// Changes how many pending chunks this session holds before
    /// [`SendError::Full`] (the end of the audio stream is refused too);
    /// `None` means no limit.
    pub fn set_send_capacity(&self, capacity: Option<usize>) {
        self.shared.lock().capacity = capacity;
    }

    /// Times at which the client ended its audio stream.
    pub fn audio_stream_ends(&self) -> Vec<Timestamp> {
        self.shared.lock().stream_ends.clone()
    }

    /// Calls the client made to end its audio stream, refused ones
    /// included (on a closed session or a full queue).
    pub fn end_stream_attempts(&self) -> usize {
        self.shared.lock().end_attempts
    }

    /// Whether the session is closed, by either side.
    pub fn is_closed(&self) -> bool {
        self.shared.lock().closed
    }

    /// Completes a close the client asked for under
    /// [`FakeConnectorHandle::set_slow_close`]; returns whether one was
    /// pending.
    pub fn finish_close(&self) -> bool {
        let notify = {
            let mut state = self.shared.lock();
            if !state.closed_by_client || state.closed {
                return false;
            }
            state.push_event(SessionEvent::Closed(CloseReason::Local)).1
        };
        if let Some(notify) = notify {
            notify.notify();
        }
        true
    }

    /// Whether the client closed the session.
    pub fn closed_by_client(&self) -> bool {
        self.shared.lock().closed_by_client
    }

    /// Sets the running total of audio blocks the receiving half reports
    /// dropped, as an adapter with a full receive queue would.
    pub fn set_dropped_audio(&self, total: u64) {
        self.shared.lock().dropped_audio = total;
    }
}

impl SessionTx for FakeTx {
    fn send_audio(&mut self, pcm: &[i16]) -> Result<(), SendError> {
        let mut state = self.shared.lock();
        if state.closed || state.closed_by_client {
            return Err(SendError::Closed);
        }
        if !state.ready {
            return Err(SendError::NotReady);
        }
        let pending = state.sent.len() - state.pending_from;
        if state.capacity.is_some_and(|max| pending >= max) {
            return Err(SendError::Full);
        }
        let at = state.clock.now();
        state.sent.push(SentChunk {
            at,
            samples: pcm.to_vec(),
        });
        Ok(())
    }

    fn end_audio_stream(&mut self) -> Result<(), SendError> {
        let mut state = self.shared.lock();
        state.end_attempts += 1;
        if state.closed || state.closed_by_client {
            return Err(SendError::Closed);
        }
        if !state.ready {
            return Err(SendError::NotReady);
        }
        // The end goes through the same outgoing queue as audio.
        let pending = state.sent.len() - state.pending_from;
        if state.capacity.is_some_and(|max| pending >= max) {
            return Err(SendError::Full);
        }
        let at = state.clock.now();
        state.stream_ends.push(at);
        Ok(())
    }

    fn close(&mut self) {
        let notify = {
            let mut state = self.shared.lock();
            if state.closed || (state.closed_by_client && state.slow_close) {
                return;
            }
            state.closed_by_client = true;
            if state.slow_close {
                return;
            }
            state.push_event(SessionEvent::Closed(CloseReason::Local)).1
        };
        if let Some(notify) = notify {
            notify.notify();
        }
    }
}

impl SessionRx for FakeRx {
    fn try_recv(&mut self) -> Option<SessionEvent> {
        self.shared.lock().events.pop_front()
    }

    fn set_notify(&mut self, notify: Notify) {
        self.shared.lock().notify = Some(notify);
    }

    fn dropped_audio(&self) -> u64 {
        self.shared.lock().dropped_audio
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::config::languages::LanguageCode;
    use anyvox_core::config::voices::VoiceChoice;
    use std::time::Duration;

    fn config() -> SessionConfig {
        SessionConfig {
            target_language: LanguageCode::new("en").unwrap(),
            voice: VoiceChoice::Reproduced,
        }
    }

    #[test]
    fn refuses_audio_until_ready_then_records_it() {
        let (connector, handle) = FakeConnector::new();
        let mut pair = connector.open(&config());
        assert_eq!(pair.tx.send_audio(&[1, 2]), Err(SendError::NotReady));

        let session = handle.last().unwrap();
        assert_eq!(session.config(), config());
        session.emit(SessionEvent::Ready);
        assert_eq!(pair.rx.try_recv(), Some(SessionEvent::Ready));
        pair.tx.send_audio(&[1, 2]).unwrap();
        pair.tx.send_audio(&[3]).unwrap();
        assert_eq!(session.sent_chunks(), vec![vec![1, 2], vec![3]]);
        assert_eq!(session.sent_samples(), vec![1, 2, 3]);
    }

    #[test]
    fn delivers_events_in_order() {
        let (connector, handle) = FakeConnector::new();
        handle.set_open_behavior(OpenBehavior::Ready);
        let mut pair = connector.open(&config());
        let session = handle.last().unwrap();
        session.emit(SessionEvent::Audio(vec![0; 4]));
        session.emit(SessionEvent::GoAway {
            time_left: Duration::from_secs(50),
        });
        assert_eq!(pair.rx.try_recv(), Some(SessionEvent::Ready));
        assert_eq!(pair.rx.try_recv(), Some(SessionEvent::Audio(vec![0; 4])));
        assert!(matches!(
            pair.rx.try_recv(),
            Some(SessionEvent::GoAway { .. })
        ));
        assert_eq!(pair.rx.try_recv(), None);
    }

    #[test]
    fn client_close_ends_the_session() {
        let (connector, handle) = FakeConnector::new();
        handle.set_open_behavior(OpenBehavior::Ready);
        let mut pair = connector.open(&config());
        pair.tx.close();
        pair.tx.close();
        let session = handle.last().unwrap();
        assert!(session.closed_by_client());
        assert_eq!(handle.open_now(), 0);
        assert_eq!(pair.tx.send_audio(&[0]), Err(SendError::Closed));
        assert_eq!(pair.rx.try_recv(), Some(SessionEvent::Ready));
        assert_eq!(
            pair.rx.try_recv(),
            Some(SessionEvent::Closed(CloseReason::Local))
        );
        assert_eq!(pair.rx.try_recv(), None);
        assert!(!session.emit(SessionEvent::Ready));
    }

    #[test]
    fn a_slow_close_counts_until_finished() {
        let (connector, handle) = FakeConnector::new();
        handle.set_open_behavior(OpenBehavior::Ready);
        handle.set_slow_close(true);
        let mut pair = connector.open(&config());
        pair.tx.close();
        assert_eq!(handle.open_now(), 1, "still closing");
        assert_eq!(pair.tx.send_audio(&[0]), Err(SendError::Closed));
        assert_eq!(pair.rx.try_recv(), Some(SessionEvent::Ready));
        assert_eq!(pair.rx.try_recv(), None);
        assert_eq!(handle.finish_closes(), 1);
        assert_eq!(handle.finish_closes(), 0);
        assert_eq!(handle.open_now(), 0);
        assert_eq!(
            pair.rx.try_recv(),
            Some(SessionEvent::Closed(CloseReason::Local))
        );
    }

    #[test]
    fn failing_open_closes_at_once() {
        let (connector, handle) = FakeConnector::new();
        handle.set_open_behavior(OpenBehavior::Fail(CloseReason::KeyRejected));
        let mut pair = connector.open(&config());
        assert_eq!(
            pair.rx.try_recv(),
            Some(SessionEvent::Closed(CloseReason::KeyRejected))
        );
        assert!(!handle.last().unwrap().closed_by_client());
        assert_eq!(handle.opened(), 1);
    }

    #[test]
    fn full_until_the_test_takes_pending_chunks() {
        let (connector, handle) = FakeConnector::new();
        handle.set_open_behavior(OpenBehavior::Ready);
        handle.set_send_capacity(Some(2));
        let mut pair = connector.open(&config());
        let session = handle.last().unwrap();
        pair.tx.send_audio(&[1]).unwrap();
        pair.tx.send_audio(&[2]).unwrap();
        assert_eq!(pair.tx.send_audio(&[3]), Err(SendError::Full));
        assert_eq!(session.pending(), 2);
        let taken = session.take_pending();
        assert_eq!(taken.len(), 2);
        assert_eq!(session.pending(), 0);
        pair.tx.send_audio(&[3]).unwrap();
        assert_eq!(session.sent_samples(), vec![1, 2, 3]);
    }

    #[test]
    fn sends_and_stream_end_are_stamped_with_the_clock() {
        let clock = FakeClock::new();
        let (connector, handle) = FakeConnector::with_clock(clock.clone());
        handle.set_open_behavior(OpenBehavior::Ready);
        let mut pair = connector.open(&config());
        let session = handle.last().unwrap();
        pair.tx.send_audio(&[1]).unwrap();
        clock.advance(Duration::from_millis(100));
        pair.tx.send_audio(&[2]).unwrap();
        pair.tx.end_audio_stream().unwrap();
        let log = session.sent_log();
        assert_eq!(log[0].at, Timestamp::ZERO);
        assert_eq!(log[1].at.since_origin(), Duration::from_millis(100));
        assert_eq!(
            session.audio_stream_ends(),
            vec![Timestamp::from_origin(Duration::from_millis(100))]
        );
        assert!(!format!("{:?}", log[0]).contains("[1]"));
        pair.tx.close();
        assert_eq!(pair.tx.end_audio_stream(), Err(SendError::Closed));
    }

    #[test]
    fn end_of_stream_needs_a_ready_session() {
        let (connector, _handle) = FakeConnector::new();
        let mut pair = connector.open(&config());
        assert_eq!(pair.tx.end_audio_stream(), Err(SendError::NotReady));
    }

    #[test]
    fn queued_behaviors_apply_in_order_then_fall_back() {
        let (connector, handle) = FakeConnector::new();
        handle.set_open_behavior(OpenBehavior::Ready);
        handle.queue_open_behaviors([
            OpenBehavior::Fail(CloseReason::Network),
            OpenBehavior::Pending,
        ]);
        let mut first = connector.open(&config());
        let mut second = connector.open(&config());
        let mut third = connector.open(&config());
        assert_eq!(
            first.rx.try_recv(),
            Some(SessionEvent::Closed(CloseReason::Network))
        );
        assert_eq!(second.rx.try_recv(), None);
        assert_eq!(third.rx.try_recv(), Some(SessionEvent::Ready));
    }
}
