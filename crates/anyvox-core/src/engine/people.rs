//! A voice for each person heard, in the inbound direction: when it
//! starts, stops and gives up (`people_split.rs` runs it).
//!
//! It works as the separation of two voices does (`separation.rs`), and
//! never at the same time: people are told apart once what that needs is
//! ready, and everyone has one voice until then, or after a failure, until
//! translation is next switched on.
//!
//! While the option is wanted, the inbound direction's own session speaks
//! with the first person's voice and is sent speech only, even in the
//! "listen" mode: a session sent the silence of those who do not speak
//! would cost as much as if they spoke.

use crate::api::event::EngineEvent;
use crate::api::separation::{SeparationFallback, SeparationSnapshot, SeparationState};
use crate::api::snapshot::{DirectionSnapshot, OutputRoute};
use crate::config::direction::Direction;
use crate::config::settings::Settings;
use crate::config::voices::VoiceChoice;
use crate::engine::engine::Engine;
use crate::engine::extra_voice::{ExtraVoice, is_serving};
use crate::engine::people_split::People;
use crate::people::MAX_PEOPLE;
use crate::ports::clock::Timestamp;
use crate::ports::separator::SeparatorState;
use crate::ports::voice_print::VoicePrinter;
use crate::session::state::SessionState;

/// Where telling people apart stands, beside the voices themselves.
#[derive(Debug, Default)]
pub(super) struct PeopleControl {
    /// Printer getting ready.
    opening: Option<Box<dyn VoicePrinter>>,
    /// Why it gave up, until translation is next switched on.
    fallback: Option<SeparationFallback>,
    /// Whether the inbound session was last set up for the first person.
    first_person: bool,
}

impl PeopleControl {
    /// Lets a printer that was missing be tried again; returns whether one
    /// was.
    pub(super) fn forget_unavailable(&mut self) -> bool {
        self.fallback
            .take_if(|reason| *reason == SeparationFallback::Unavailable)
            .is_some()
    }

    fn reset(&mut self) {
        self.opening = None;
        self.fallback = None;
    }
}

/// The voice of each person: the one chosen, or the default one.
pub(super) fn people_voices(
    settings: &Settings,
    defaults: &[VoiceChoice; MAX_PEOPLE],
) -> [VoiceChoice; MAX_PEOPLE] {
    std::array::from_fn(|index| {
        settings.people_voices[index]
            .clone()
            .unwrap_or_else(|| defaults[index].clone())
    })
}

impl Engine {
    /// Starts, stops or watches both ways of telling voices apart, then
    /// publishes their state. Cheap: run on every tick and whenever their
    /// conditions may change.
    pub(super) fn update_voices(&mut self, now: Timestamp) {
        self.share_block();
        self.update_separation(now);
        self.update_people(now);
        self.sync_first_person();
    }

    /// Sets the inbound direction's session up for the first person, or
    /// back for everyone, when that changes.
    pub(super) fn sync_first_person(&mut self) {
        let wanted = self.has_first_person();
        if wanted == self.people.first_person {
            return;
        }
        self.people.first_person = wanted;
        let gating = self.listen_gating();
        self.inbound.set_gating(gating, &mut self.events);
        self.configure_direction(Direction::Inbound);
    }

    /// Whether the inbound direction's session is the first person's. It
    /// stays so once the service refuses one more session: opening another
    /// one, only to change its voice, could be refused as well and leave
    /// nobody translated.
    pub(super) fn has_first_person(&self) -> bool {
        let kept = matches!(
            self.people.fallback,
            None | Some(SeparationFallback::SecondSessionRefused)
        );
        self.snapshot.settings.voice_per_person && kept && self.deps.voice_prints.is_available()
    }

    /// The inbound direction as shown: its own state, or that of another
    /// person's session while its own has nothing to do.
    pub(super) fn shown_inbound(&self) -> DirectionSnapshot {
        let mut shown = self.inbound.state().snapshot().clone();
        let Some(people) = self.inbound.people.as_deref() else {
            return shown;
        };
        let others = || people.extras.iter().map(|e| e.direction.state().snapshot());
        if matches!(shown.state, SessionState::Dormant | SessionState::Idle) {
            let busy = [
                SessionState::Streaming,
                SessionState::Renewing,
                SessionState::Connecting,
                SessionState::Backoff,
            ];
            if let Some(state) = busy
                .into_iter()
                .find(|state| others().any(|other| other.state == *state))
            {
                shown.state = state;
            }
        }
        if others().any(|other| other.output == OutputRoute::Translation) {
            shown.output = OutputRoute::Translation;
        }
        shown.untranslated |= others().any(|other| other.untranslated);
        shown
    }

    fn update_people(&mut self, now: Timestamp) {
        let people = SeparationSnapshot {
            available: self.deps.voice_prints.is_available(),
            state: self.step_people(now),
        };
        if people != self.snapshot.people {
            self.snapshot.people = people;
            self.mark_changed();
            self.events.push_back(EngineEvent::PeopleChanged(people));
        }
    }

    fn step_people(&mut self, now: Timestamp) -> SeparationState {
        if !self.inbound.is_active() {
            self.people.reset();
            if let Some(people) = self.inbound.people.as_deref_mut() {
                people.stop(now);
            }
            return SeparationState::Off;
        }
        if !self.snapshot.settings.voice_per_person {
            self.people.reset();
            self.inbound.end_people(now, &mut self.events);
            return SeparationState::Off;
        }
        if self.people.fallback.is_none() {
            self.people.fallback = self.people_failure(now);
        }
        if let Some(reason) = self.people.fallback {
            self.people.opening = None;
            self.inbound.end_people(now, &mut self.events);
            return SeparationState::FellBack(reason);
        }
        let people = self.inbound.people.as_deref();
        if people.is_some_and(|people| people.line().is_some()) {
            return SeparationState::On;
        }
        // Switched off then on again, or the other way of telling voices
        // apart still ending: one thing at a time.
        let ended = self.inbound.end_people(now, &mut self.events);
        if !ended || self.inbound.second().is_some_and(|s| s.line().is_some()) {
            return SeparationState::Preparing;
        }
        self.open_people(now)
    }

    /// Opens the printer, or starts telling people apart once it is ready.
    fn open_people(&mut self, now: Timestamp) -> SeparationState {
        let opening = self
            .people
            .opening
            .take()
            .or_else(|| self.deps.voice_prints.open());
        if let Some(printer) = opening {
            match printer.state() {
                SeparatorState::Running => {
                    self.ensure_people();
                    if let Some(people) = self.inbound.people.as_deref_mut() {
                        people.start(printer, now);
                    }
                    return SeparationState::On;
                }
                SeparatorState::Preparing => {
                    self.people.opening = Some(printer);
                    return SeparationState::Preparing;
                }
                SeparatorState::Failed => {}
            }
        }
        let reason = SeparationFallback::Unavailable;
        self.people.fallback = Some(reason);
        SeparationState::FellBack(reason)
    }

    /// Why telling people apart must stop, if it must.
    fn people_failure(&mut self, now: Timestamp) -> Option<SeparationFallback> {
        let own_works = is_serving(self.inbound.state().snapshot().state);
        let people = self.inbound.people.as_deref_mut()?;
        let line = people.line()?;
        if line.has_failed() {
            return Some(SeparationFallback::Unavailable);
        }
        if line.is_too_slow() {
            return Some(SeparationFallback::TooSlow);
        }
        let others_work = own_works || people.extras.iter().any(ExtraVoice::is_serving);
        let mut refused = false;
        for extra in &mut people.extras {
            if extra.is_refused(others_work, now) {
                // Nothing more will come of it: no need to wait for its end.
                extra.stop(now);
                refused = true;
            }
        }
        refused.then_some(SeparationFallback::SecondSessionRefused)
    }

    /// Creates the other people's voices the first time. They are kept
    /// afterwards: their usage goes on counting.
    fn ensure_people(&mut self) {
        if self.inbound.people.is_some() {
            return;
        }
        let volume = self.snapshot.settings.translation_volume;
        self.inbound.people = Some(Box::new(People::new(&self.policy, volume)));
        self.configure_extras();
        self.share_block();
    }
}
