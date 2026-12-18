//! What a direction does with what it hears when each person has a voice
//! of their own: the first voice is the direction's own session, the others
//! are [`ExtraVoice`]s.
//!
//! The line ([`PeopleLine`]) holds the sound back until who speaks is
//! known, then gives it in bursts: each block goes to the session of its
//! person, as late blocks do (sent, not played), while the others hear
//! nothing. What each session gives back is played block by block
//! meanwhile, at the pace of the source.

use std::time::Duration;

use crate::audio::level::Level;
use crate::config::volume::Volume;
use crate::engine::direction::{Events, OutboundDirection};
use crate::engine::extra_voice::ExtraVoice;
use crate::people::MAX_PEOPLE;
use crate::people::line::PeopleLine;
use crate::ports::clock::Timestamp;
use crate::ports::voice_print::VoicePrinter;
use crate::separation::line::HeardBlock;
use crate::session::policy::Policy;

/// Voices besides the direction's own.
pub const EXTRA_PEOPLE: usize = MAX_PEOPLE - 1;

/// Longest wait for the other voices to finish once nobody is told apart
/// any more.
const ENDING_MAX: Duration = Duration::from_secs(10);

/// The other people's voices and the line telling who speaks.
#[derive(Debug)]
pub struct People {
    /// Voices 1 to 3; voice 0 is the direction's own.
    pub(super) extras: [ExtraVoice; EXTRA_PEOPLE],
    line: Option<PeopleLine>,
    /// Since when the other voices finish what they were told.
    ending_since: Option<Timestamp>,
}

impl People {
    /// Voices without line nor sessions, played at `volume`.
    pub(super) fn new(policy: &Policy, volume: Volume) -> Self {
        Self {
            extras: std::array::from_fn(|_| ExtraVoice::new(policy, volume)),
            line: None,
            ending_since: None,
        }
    }

    /// Tells people apart from now on.
    pub(super) fn start(&mut self, printer: Box<dyn VoicePrinter>, now: Timestamp) {
        self.line = Some(PeopleLine::new(printer));
        self.ending_since = None;
        for extra in &mut self.extras {
            extra.start(now);
        }
    }

    /// Stops at once, dropping what is held back.
    pub(super) fn stop(&mut self, now: Timestamp) {
        self.line = None;
        self.ending_since = None;
        for extra in &mut self.extras {
            extra.stop(now);
        }
    }

    /// The line, while people are told apart.
    pub(super) fn line(&self) -> Option<&PeopleLine> {
        self.line.as_ref()
    }

    /// Whether people are told apart, or were until a moment ago.
    pub(super) fn is_running(&self) -> bool {
        self.line.is_some() || self.ending_since.is_some()
    }
}

impl OutboundDirection {
    /// Hears a block while people are told apart; returns it when they are
    /// not.
    pub(super) fn hear_people(
        &mut self,
        now: Timestamp,
        heard: HeardBlock,
        caught_up: bool,
        events: &mut Events,
    ) -> Option<HeardBlock> {
        let slot = heard.start;
        let Some(people) = self.people.as_deref_mut() else {
            return Some(heard);
        };
        // Taken out for the time its blocks are handed to the sessions.
        let Some(mut line) = people.line.take() else {
            if !caught_up {
                for extra in &mut people.extras {
                    extra.rest(now, slot);
                }
            }
            return Some(heard);
        };
        let peak = Level::measure(heard.block.samples()).peak;
        line.push(heard, |voice, block| {
            self.send_to_person(voice, &block, events);
        });
        if let Some(people) = self.people.as_deref_mut() {
            people.line = Some(line);
        }
        if !caught_up {
            self.play_all(now, slot, peak, events);
        }
        None
    }

    /// Plays the block of `slot` on every voice, nothing new being sent;
    /// `heard` is the peak of what is heard meanwhile.
    pub(super) fn play_all(
        &mut self,
        now: Timestamp,
        slot: Timestamp,
        heard: f32,
        events: &mut Events,
    ) {
        for extra in self.extras_mut() {
            extra.play_gap(now, slot);
        }
        self.others_peak = heard;
        self.process_gap(now, slot, events);
    }

    /// Sends a block to the session of `voice`; the others hear nothing.
    fn send_to_person(&mut self, voice: usize, heard: &HeardBlock, events: &mut Events) {
        let speaks = |index: usize| index == voice && !heard.missing;
        self.others_peak = if speaks(0) {
            0.0
        } else {
            Level::measure(heard.block.samples()).peak
        };
        if let Some(people) = self.people.as_deref_mut() {
            for (index, extra) in people.extras.iter_mut().enumerate() {
                let direction = &mut extra.direction;
                if speaks(index + 1) {
                    direction.process_caught_up(heard.start, &heard.block, &mut extra.events);
                } else {
                    direction.process_unheard(heard.start, &mut extra.events);
                }
            }
        }
        if speaks(0) {
            self.process_caught_up(heard.start, &heard.block, events);
        } else {
            self.process_unheard(heard.start, events);
        }
    }

    /// Ends the telling apart without losing a word: what the line held
    /// back goes to the person speaking, then the other voices finish their
    /// sentences (for [`ENDING_MAX`] at most) while the direction's own
    /// session translates everyone. To be called until it returns whether
    /// it is over.
    pub(super) fn end_people(&mut self, now: Timestamp, events: &mut Events) -> bool {
        let Some(people) = self.people.as_deref_mut() else {
            return true;
        };
        if let Some(mut line) = people.line.take() {
            people.ending_since = Some(now);
            let speaking = line.current_voice();
            // A voice just refused translates nothing.
            let refused = speaking
                .checked_sub(1)
                .is_some_and(|index| !people.extras[index].direction.is_active());
            let voice = if refused { 0 } else { speaking };
            for held in line.into_held() {
                self.send_to_person(voice, &held, events);
            }
            return false;
        }
        let Some(since) = people.ending_since else {
            return true;
        };
        let waits = now.saturating_duration_since(since) < ENDING_MAX;
        if waits && people.extras.iter().any(ExtraVoice::is_busy) {
            return false;
        }
        people.stop(now);
        true
    }

    /// Every voice besides the direction's own.
    pub(super) fn extras(&self) -> impl Iterator<Item = &ExtraVoice> {
        let second = self.second.as_deref().map(|second| &second.voice);
        let people = self.people.as_deref().map(|people| &people.extras);
        second.into_iter().chain(people.into_iter().flatten())
    }

    /// Every voice besides the direction's own.
    pub(super) fn extras_mut(&mut self) -> impl Iterator<Item = &mut ExtraVoice> {
        let second = self.second.as_deref_mut().map(|second| &mut second.voice);
        let people = self.people.as_deref_mut().map(|p| &mut p.extras);
        second.into_iter().chain(people.into_iter().flatten())
    }

    /// Takes the latencies the other people's voices measured, as this
    /// direction's own, and drops what else they tell.
    pub(super) fn gather_latencies(&mut self, now: Timestamp, events: &mut Events) {
        let Some(mut people) = self.people.take() else {
            return;
        };
        for extra in &mut people.extras {
            for event in extra.events.drain(..) {
                if let crate::api::event::EngineEvent::LatencyMeasured { latency, .. } = event {
                    self.latency.record(latency);
                    self.report_latency(now, latency, events);
                }
            }
        }
        self.people = Some(people);
    }
}
