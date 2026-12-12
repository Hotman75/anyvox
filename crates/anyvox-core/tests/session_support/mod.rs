//! Simulated call for supervisor tests: fake clock, a fake translation
//! service that echoes what it receives, a scripted speaker per direction,
//! an outgoing queue standing in for the uplink and a player.
//!
//! Every step is 100 ms. Outgoing chunks are tiny markers (one per step of
//! speech, numbered) so hours of speech stay cheap; the service echoes them
//! after a fixed latency, tagged with the session that translated them.

#![allow(dead_code, reason = "shared by several test files")]

pub mod slow_close;

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anyvox_core::config::languages::LanguageCode;
use anyvox_core::config::voices::VoiceChoice;
use anyvox_core::ports::clock::Timestamp;
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::translation::{SessionConfig, SessionEvent, TranslationConnector};
use anyvox_core::session::action::SendRoute;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_core::session::gate::RenewalGate;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::supervisor::{Supervisor, SupervisorOutput};
use anyvox_testkit::fake_clock::FakeClock;
use anyvox_testkit::fake_session::{FakeConnector, FakeConnectorHandle, FakeSessionControl};

/// Simulation step, also the length of one chunk.
pub const STEP_MS: u64 = 100;
/// Time from opening to `Ready`.
pub const HANDSHAKE_MS: u64 = 300;
/// Time from a chunk sent to its translation received.
pub const LATENCY_MS: u64 = 200;
/// Session age at which the service sends `goAway` (observed in the spike).
pub const GO_AWAY_AT_MS: u64 = 57 * MINUTE + 10_000;
/// Session age at which the service closes it.
pub const DEADLINE_AT_MS: u64 = 58 * MINUTE;
/// Most chunks held while connecting (5 s, as the uplink's queue).
pub const HOLD_MAX: usize = 50;

pub const MINUTE: u64 = 60_000;

const MARKER: i16 = 1000;
const TAG_BASE: i16 = 2000;

pub fn config(language: &str) -> SessionConfig {
    SessionConfig {
        target_language: LanguageCode::new(language).expect("valid code"),
        voice: VoiceChoice::Reproduced,
    }
}

/// Outgoing chunk for speech chunk `index`.
fn speech_chunk(index: u64) -> Vec<i16> {
    let hi = i16::try_from(index / 30_000).expect("index in range");
    let lo = i16::try_from(index % 30_000).expect("index in range");
    vec![MARKER, MARKER + hi, MARKER + lo]
}

/// Speech chunk index and translating session (1-based) of a played chunk.
fn parse(samples: &[i16]) -> Option<(u64, usize)> {
    match samples {
        [MARKER, hi, lo, tag] => {
            let index =
                u64::try_from(hi - MARKER).ok()? * 30_000 + u64::try_from(lo - MARKER).ok()?;
            Some((index, usize::try_from(tag - TAG_BASE).ok()?))
        }
        _ => None,
    }
}

/// One session as seen by the fake service.
struct Served {
    control: FakeSessionControl,
    number: usize,
    opened_at: u64,
    ready: bool,
    go_away_sent: bool,
    echoes: VecDeque<(u64, Vec<i16>)>,
}

/// Fake translation service behind the fake connector.
pub struct Service {
    handle: FakeConnectorHandle,
    served: Vec<Served>,
    /// Session numbers (1-based) with the time they were first seen.
    pub opens: Vec<u64>,
}

impl Service {
    fn step(&mut self, now: u64) {
        for control in self.handle.sessions().into_iter().skip(self.served.len()) {
            self.opens.push(now);
            self.served.push(Served {
                control,
                number: self.served.len() + 1,
                opened_at: now,
                ready: false,
                go_away_sent: false,
                echoes: VecDeque::new(),
            });
        }
        for served in &mut self.served {
            if served.control.is_closed() {
                continue;
            }
            if !served.ready && now >= served.opened_at + HANDSHAKE_MS {
                served.ready = true;
                served.control.emit(SessionEvent::Ready);
            }
            if served.ready {
                for chunk in served.control.take_pending() {
                    let at = u64::try_from(chunk.at.since_origin().as_millis()).expect("ms");
                    let mut samples = chunk.samples;
                    if samples[0] == MARKER {
                        samples.push(TAG_BASE + i16::try_from(served.number).expect("few"));
                    }
                    served.echoes.push_back((at + LATENCY_MS, samples));
                }
            }
            while served.echoes.front().is_some_and(|(due, _)| *due <= now) {
                let (_, samples) = served.echoes.pop_front().expect("checked");
                served.control.emit(SessionEvent::Audio(samples));
            }
            let age = now - served.opened_at;
            if !served.go_away_sent && age >= GO_AWAY_AT_MS {
                served.go_away_sent = true;
                served.control.emit(SessionEvent::GoAway {
                    time_left: Duration::from_millis(DEADLINE_AT_MS - GO_AWAY_AT_MS),
                });
            }
            if age >= DEADLINE_AT_MS {
                served
                    .control
                    .emit(SessionEvent::Closed(CloseReason::Deadline));
            }
        }
    }

    /// Controls of every session, oldest first.
    pub fn session(&self, number: usize) -> FakeSessionControl {
        self.handle.sessions()[number - 1].clone()
    }
}

/// A speech chunk played out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Played {
    pub index: u64,
    pub session: usize,
    pub at: u64,
}

/// One translation direction: speaker, outgoing queue, supervisor, player.
pub struct Direction {
    pub sup: Supervisor,
    speaking: bool,
    next_index: u64,
    held: VecDeque<Vec<i16>>,
    /// Speech chunk indices that start an utterance.
    pub utterance_starts: HashSet<u64>,
    /// Speech chunks dropped before reaching a session.
    pub dropped: u64,
    queue: VecDeque<Vec<i16>>,
    pub played: Vec<Played>,
    pub outputs: Vec<SupervisorOutput>,
}

impl Direction {
    pub fn spoken(&self) -> u64 {
        self.next_index
    }

    fn speak(&mut self, speaking: bool) {
        if speaking != self.speaking {
            self.speaking = speaking;
            if speaking {
                self.utterance_starts.insert(self.next_index);
                self.sup.speech_started();
            } else {
                self.sup.speech_ended();
            }
        }
    }

    /// Stands in for the uplink: holds while connecting, sends when routed.
    fn send(&mut self) {
        let chunk = if self.speaking {
            self.next_index += 1;
            speech_chunk(self.next_index - 1)
        } else {
            vec![0; 3]
        };
        let is_speech = |c: &Vec<i16>| c[0] == MARKER;
        match self.sup.route() {
            SendRoute::Discard => {
                self.dropped += self.held.iter().filter(|c| is_speech(c)).count() as u64;
                self.dropped += u64::from(is_speech(&chunk));
                self.held.clear();
            }
            SendRoute::Hold => {
                self.held.push_back(chunk);
                if self.held.len() > HOLD_MAX
                    && let Some(old) = self.held.pop_front()
                {
                    self.dropped += u64::from(is_speech(&old));
                }
            }
            SendRoute::Send(_) => {
                self.held.push_back(chunk);
                let tx = self.sup.sender().expect("routed session");
                for chunk in self.held.drain(..) {
                    tx.send_audio(&chunk).expect("chunk accepted");
                }
                self.sup.held_audio_sent();
            }
        }
    }

    fn receive(&mut self, now: u64) {
        self.sup.poll();
        while let Some(output) = self.sup.next_output() {
            match output {
                SupervisorOutput::Translated(samples) => self.queue.push_back(samples),
                other => self.outputs.push(other),
            }
        }
        if let Some(samples) = self.queue.pop_front()
            && let Some((index, session)) = parse(&samples)
        {
            self.played.push(Played {
                index,
                session,
                at: now,
            });
        }
    }

    /// Longest silence inside an utterance, between the end of one speech
    /// chunk and the start of the next.
    pub fn longest_gap(&self) -> u64 {
        self.played
            .windows(2)
            .filter(|w| !self.utterance_starts.contains(&w[1].index))
            .map(|w| w[1].at - (w[0].at + STEP_MS))
            .max()
            .unwrap_or(0)
    }

    /// Every speech chunk was played exactly once, in order.
    pub fn assert_complete(&self) {
        assert_eq!(self.dropped, 0, "speech dropped before sending");
        let indices: Vec<u64> = self.played.iter().map(|p| p.index).collect();
        let expected: Vec<u64> = (0..self.next_index).collect();
        if let Some(at) =
            (0..indices.len().max(expected.len())).find(|&i| indices.get(i) != expected.get(i))
        {
            let around = |v: &[u64]| v[at.saturating_sub(3)..(at + 4).min(v.len())].to_vec();
            panic!(
                "speech lost, repeated or reordered at {at}: played {:?}, expected {:?}, {:?}",
                around(&indices),
                around(&expected),
                self.played
                    .get(at.saturating_sub(3)..(at + 4).min(self.played.len()))
            );
        }
    }

    /// Sessions that translated at least one played chunk, in order.
    pub fn translating_sessions(&self) -> Vec<usize> {
        let mut sessions: Vec<usize> = self.played.iter().map(|p| p.session).collect();
        sessions.dedup();
        sessions
    }
}

/// Whole simulation: shared clock, connector, service and gate.
pub struct Sim {
    pub clock: FakeClock,
    pub handle: FakeConnectorHandle,
    pub service: Service,
    pub dirs: Vec<Direction>,
    pub now: u64,
    /// Most sessions open at once, both directions together.
    pub max_open: usize,
    /// Most sessions open or closing at once, when closures are slow.
    peak_in_use: Option<Arc<AtomicUsize>>,
}

impl Sim {
    /// `directions` supervisors sharing one connector and one renewal gate.
    pub fn new(directions: usize) -> Self {
        Self::build(directions, None)
    }

    /// Like [`Sim::new`], but every closure takes `delay` to be reported.
    pub fn with_slow_close(directions: usize, delay: Duration) -> Self {
        Self::build(directions, Some(delay))
    }

    fn build(directions: usize, close_delay: Option<Duration>) -> Self {
        let clock = FakeClock::new();
        let (connector, handle) = FakeConnector::with_clock(clock.clone());
        let mut connector: Arc<dyn TranslationConnector> = Arc::new(connector);
        let mut in_use = None;
        if let Some(delay) = close_delay {
            let slow = slow_close::SlowClose::new(connector, clock.clone(), delay);
            in_use = Some(slow.peak());
            connector = Arc::new(slow);
        }
        let gate = RenewalGate::new();
        let dirs = (0..directions)
            .map(|_| Direction {
                sup: Supervisor::new(
                    Arc::clone(&connector),
                    Arc::new(clock.clone()),
                    gate.clone(),
                    config("en"),
                    Policy::default(),
                    Notify::noop(),
                ),
                speaking: false,
                next_index: 0,
                held: VecDeque::new(),
                utterance_starts: HashSet::new(),
                dropped: 0,
                queue: VecDeque::new(),
                played: Vec::new(),
                outputs: Vec::new(),
            })
            .collect();
        Self {
            clock,
            service: Service {
                handle: handle.clone(),
                served: Vec::new(),
                opens: Vec::new(),
            },
            handle,
            dirs,
            now: 0,
            max_open: 0,
            peak_in_use: in_use,
        }
    }

    /// Advances one step; `script(direction, now)` says who speaks.
    pub fn step(&mut self, script: &dyn Fn(usize, u64) -> bool) {
        self.now += STEP_MS;
        self.clock
            .set(Timestamp::from_origin(Duration::from_millis(self.now)));
        for (i, dir) in self.dirs.iter_mut().enumerate() {
            // Same order as the engine: the speech change reaches the
            // supervisor before the route is read and audio is sent.
            dir.speak(script(i, self.now));
            dir.send();
        }
        self.service.step(self.now);
        for dir in &mut self.dirs {
            dir.receive(self.now);
        }
        self.max_open = self.max_open.max(self.handle.open_now());
    }

    /// Steps until `until` ms.
    pub fn run_until(&mut self, until: u64, script: &dyn Fn(usize, u64) -> bool) {
        while self.now < until {
            self.step(script);
        }
    }
}

impl Sim {
    /// Most sessions open or closing at once (slow closures only).
    pub fn max_in_use(&self) -> usize {
        self.peak_in_use
            .as_ref()
            .map_or(0, |peak| peak.load(Ordering::SeqCst))
    }

    /// Everyone stops talking for five seconds so translations in flight
    /// are played out.
    pub fn settle(&mut self) {
        let until = self.now + 5_000;
        self.run_until(until, &|_, _| false);
    }
}

/// Talks `talk_ms` then pauses `pause_ms`, over and over.
pub fn conversation(now: u64, talk_ms: u64, pause_ms: u64) -> bool {
    now % (talk_ms + pause_ms) < talk_ms
}
