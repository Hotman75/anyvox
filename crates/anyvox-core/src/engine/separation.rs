//! Separation of two people speaking at once, in the inbound direction:
//! when it starts, stops and gives up (`second_voice.rs` runs it).
//!
//! The separator is opened when the direction starts translating with
//! [`Settings::separate_voices`](crate::config::settings::Settings::separate_voices)
//! on; what is heard is translated whole until it is ready. A computer that
//! does not keep up, a second session the service refuses or a separator
//! missing bring back the whole sound, with the reason in the snapshot,
//! until translation is next switched on (or, for a missing separator, until
//! the option is asked for again). Giving each person their own voice
//! (`people.rs`) takes over this when both are asked for.

use crate::api::event::EngineEvent;
use crate::api::separation::{SeparationFallback, SeparationSnapshot, SeparationState};
use crate::engine::engine::Engine;
use crate::engine::extra_sessions::Extra;
use crate::engine::extra_voice::is_serving;
use crate::engine::people_split::People;
use crate::engine::second_voice::SecondVoice;
use crate::ports::clock::Timestamp;
use crate::ports::separator::{SeparatorState, VoiceSeparator};

/// Where the separation stands, beside the second voice itself.
#[derive(Debug, Default)]
pub(super) struct SeparationControl {
    /// Separator getting ready.
    opening: Option<Box<dyn VoiceSeparator>>,
    /// Why it gave up, until translation is next switched on.
    fallback: Option<SeparationFallback>,
}

impl SeparationControl {
    /// Lets a separator that was missing be tried again; returns whether
    /// one was.
    pub(super) fn forget_unavailable(&mut self) -> bool {
        self.fallback
            .take_if(|reason| *reason == SeparationFallback::Unavailable)
            .is_some()
    }
}

impl Engine {
    /// Starts, stops or watches the separation, then publishes its state.
    /// Cheap: run on every tick and whenever its conditions may change.
    pub(super) fn update_separation(&mut self, now: Timestamp) {
        let state = self.step_separation(now);
        let separation = SeparationSnapshot {
            available: self.deps.separation.is_available(),
            state,
        };
        if separation != self.snapshot.separation {
            self.snapshot.separation = separation;
            self.mark_changed();
            self.events
                .push_back(EngineEvent::SeparationChanged(separation));
        }
    }

    fn step_separation(&mut self, now: Timestamp) -> SeparationState {
        if !self.inbound.is_active() {
            self.separation = SeparationControl::default();
            if let Some(second) = self.inbound.second.as_deref_mut() {
                second.stop(now);
            }
            return SeparationState::Off;
        }
        let settings = &self.snapshot.settings;
        if !settings.separate_voices || settings.voice_per_person {
            self.separation = SeparationControl::default();
            self.inbound.end_separation(now, &mut self.events);
            return SeparationState::Off;
        }
        if self.separation.fallback.is_none() {
            self.separation.fallback = self.separation_failure(now);
        }
        if let Some(reason) = self.separation.fallback {
            self.separation.opening = None;
            self.inbound.end_separation(now, &mut self.events);
            return SeparationState::FellBack(reason);
        }
        let separating = self
            .inbound
            .second()
            .and_then(SecondVoice::line)
            .map(|line| !line.is_merged());
        match separating {
            Some(true) => SeparationState::On,
            // Switched off then on again: the former line ends first.
            Some(false) if !self.inbound.end_separation(now, &mut self.events) => {
                SeparationState::Preparing
            }
            // The other way of telling voices apart ends first.
            _ if self
                .inbound
                .people
                .as_deref()
                .is_some_and(People::is_running) =>
            {
                SeparationState::Preparing
            }
            _ => self.open_separation(now),
        }
    }

    /// Opens the separator, or starts separating once it is ready.
    fn open_separation(&mut self, now: Timestamp) -> SeparationState {
        let opening = self
            .separation
            .opening
            .take()
            .or_else(|| self.deps.separation.open());
        if let Some(separator) = opening {
            match separator.state() {
                SeparatorState::Running => {
                    self.ensure_second_voice();
                    if let Some(second) = self.inbound.second.as_deref_mut() {
                        second.start(separator, now);
                    }
                    return SeparationState::On;
                }
                SeparatorState::Preparing => {
                    self.separation.opening = Some(separator);
                    return SeparationState::Preparing;
                }
                SeparatorState::Failed => {}
            }
        }
        let reason = SeparationFallback::Unavailable;
        self.separation.fallback = Some(reason);
        SeparationState::FellBack(reason)
    }

    /// Why the separation in progress must stop, if it must.
    fn separation_failure(&mut self, now: Timestamp) -> Option<SeparationFallback> {
        let first_works = is_serving(self.inbound.state().snapshot().state);
        let second = self.inbound.second.as_deref_mut()?;
        let line = second.line().filter(|line| !line.is_merged())?;
        if line.has_failed() {
            return Some(SeparationFallback::Unavailable);
        }
        if line.is_too_slow() {
            return Some(SeparationFallback::TooSlow);
        }
        if second.voice.is_refused(first_works, now) {
            // Nothing more will come of it: no need to wait for its end.
            second.voice.stop(now);
            return Some(SeparationFallback::SecondSessionRefused);
        }
        None
    }

    /// Creates the second voice the first time. It is kept afterwards: its
    /// usage goes on counting.
    fn ensure_second_voice(&mut self) {
        if self.inbound.second.is_some() {
            return;
        }
        let volume = self.snapshot.settings.translation_volume;
        self.inbound.second = Some(Box::new(SecondVoice::new(&self.policy, volume)));
        self.configure_extra(Extra::Second, None, None);
    }
}
