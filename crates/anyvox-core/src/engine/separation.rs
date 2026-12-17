//! Separation of two people speaking at once, in the inbound direction:
//! when it starts, stops and gives up (`second_voice.rs` runs it).
//!
//! The separator is opened when the direction starts translating with
//! [`Settings::separate_voices`](crate::config::settings::Settings::separate_voices)
//! on; what is heard is translated whole until it is ready. A computer that
//! does not keep up, a second session the service refuses or a separator
//! missing bring back the whole sound, with the reason in the snapshot,
//! until translation is next switched on (or, for a missing separator, until
//! the option is asked for again).

use crate::api::event::EngineEvent;
use crate::api::separation::{SeparationFallback, SeparationSnapshot, SeparationState};
use crate::engine::engine::Engine;
use crate::engine::second_voice::SecondVoice;
use crate::ports::clock::Timestamp;
use crate::ports::separator::{SeparatorState, VoiceSeparator};
use crate::ports::translation::SessionConfig;
use crate::session::state::BlockCause;
use crate::session::supervisor::Supervisor;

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
        let first_block = self.inbound.supervisor_mut().and_then(|supervisor| {
            // One attempt past a quota for both: the second voice waits
            // until the first one's session works.
            let retrying = supervisor.is_retrying_quota();
            supervisor
                .block_cause()
                .or(retrying.then_some(BlockCause::Quota))
        });
        if let Some(second) = self.inbound.second.as_deref_mut() {
            second.follow_block(first_block);
        }
        if !self.snapshot.settings.separate_voices {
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
        let first = self.inbound.state().snapshot().state;
        let second = self.inbound.second.as_deref_mut()?;
        let line = second.line().filter(|line| !line.is_merged())?;
        if line.has_failed() {
            return Some(SeparationFallback::Unavailable);
        }
        if line.is_too_slow() {
            return Some(SeparationFallback::TooSlow);
        }
        if second.is_refused(first, now) {
            // Nothing more will come of it: no need to wait for its end.
            second.direction.set_active(false, now, &mut second.events);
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
        self.configure_second_voice(None, None);
    }

    /// Creates or reconfigures the second voice's session, if there is one:
    /// the inbound direction's language, with its own voice. `carried` and
    /// `previous` as for the directions' own sessions.
    pub(super) fn configure_second_voice(
        &mut self,
        carried: Option<BlockCause>,
        previous: Option<Supervisor>,
    ) {
        let settings = &self.snapshot.settings;
        let (Some(second), Some(pair)) = (
            self.inbound.second.as_deref_mut(),
            settings.languages.as_ref(),
        ) else {
            return;
        };
        let config = SessionConfig {
            target_language: pair.mine.clone(),
            voice: settings.voice_second.clone(),
        };
        if let Some(supervisor) = second.direction.supervisor_mut() {
            supervisor.set_config(config);
            return;
        }
        let now = self.deps.clock.now();
        let supervisor = self.new_supervisor(config, previous);
        if let Some(second) = self.inbound.second.as_deref_mut() {
            second.install_supervisor(supervisor, carried, now);
        }
    }

    /// Replaces the second voice's supervisor, as the directions' ones.
    pub(super) fn renew_second_voice(&mut self, keep: impl Fn(BlockCause) -> bool) {
        let Some(second) = self.inbound.second.as_deref_mut() else {
            return;
        };
        let previous = second.direction.take_supervisor();
        let cause = previous
            .as_ref()
            .and_then(Supervisor::block_cause)
            .filter(|cause| keep(*cause));
        self.configure_second_voice(cause, previous);
    }
}
