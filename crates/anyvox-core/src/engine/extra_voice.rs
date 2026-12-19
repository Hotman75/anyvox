//! A voice translated besides the inbound direction's own: one more person
//! of the conversation (`people_split.rs`). It is a direction of its own without
//! any stream: the inbound direction hands it what it hears and plays what
//! it gives over its own translation.
//!
//! Its errors are never published: it is a help the inbound direction does
//! without when the service refuses it.

use std::fmt;
use std::time::Duration;

use crate::audio::block::AudioBlock;
use crate::audio::level::Level;
use crate::audio::voice_mix::VoiceMix;
use crate::config::volume::Volume;
use crate::engine::direction::{Events, OutboundDirection};
use crate::ports::clock::Timestamp;
use crate::session::action::SendRoute;
use crate::session::policy::Policy;
use crate::session::state::{BlockCause, SessionState};
use crate::session::supervisor::Supervisor;

/// How long the service may keep failing this session while another one
/// works before it counts as refused.
const REFUSED_AFTER: Duration = Duration::from_secs(5);

/// The chain and the session of one more voice.
pub struct ExtraVoice {
    /// Its chain, which opens no stream.
    pub(super) direction: OutboundDirection,
    /// What its chain would tell: never published as such.
    pub(super) events: Events,
    /// Block taken from the inbound direction, not its own.
    mirrored: Option<BlockCause>,
    /// Since when its session fails while another one works.
    failing_since: Option<Timestamp>,
    mix: VoiceMix,
}

impl ExtraVoice {
    /// A voice without session, played at `volume`.
    pub(super) fn new(policy: &Policy, volume: Volume) -> Self {
        let mut direction = OutboundDirection::inbound(policy, volume);
        direction.outbound.uplink_mut().set_steady(true);
        Self {
            direction,
            events: Events::new(),
            mirrored: None,
            failing_since: None,
            mix: VoiceMix::new(),
        }
    }

    /// Translates from now on. A refusal of the previous time is forgotten:
    /// the service is asked again.
    pub(super) fn start(&mut self, now: Timestamp) {
        self.failing_since = None;
        if self.mirrored.is_none() {
            self.unblock();
        }
        self.direction.set_active(true, now, &mut self.events);
    }

    /// Stops at once.
    pub(super) fn stop(&mut self, now: Timestamp) {
        self.failing_since = None;
        self.direction.set_active(false, now, &mut self.events);
    }

    /// Stops for good.
    pub(super) fn shutdown(&mut self, now: Timestamp) {
        self.direction.shutdown(now, &mut self.events);
    }

    /// Hears nothing for the block played at `slot`: nobody speaks to it.
    pub(super) fn rest(&mut self, now: Timestamp, slot: Timestamp) {
        self.direction.process_missing(now, slot, &mut self.events);
    }

    /// Plays the block of `slot` without having heard anything new.
    pub(super) fn play_gap(&mut self, now: Timestamp, slot: Timestamp) {
        self.direction.process_gap(now, slot, &mut self.events);
    }

    /// Follows a run of the inbound direction, which processed no block if
    /// `idle`.
    pub(super) fn after_run(&mut self, now: Timestamp, idle: bool) {
        if idle {
            self.direction.refresh(&mut self.events);
        }
        self.direction.judge_connection(now, &mut self.events);
    }

    /// Adds the block its chain just gave to `out`; returns its peak. Each
    /// block is played once only.
    pub(super) fn play_over(&mut self, out: &mut AudioBlock) -> f32 {
        let own = std::mem::take(&mut self.direction.out);
        let peak = Level::measure(own.samples()).peak;
        self.mix.apply(out, (peak > 0.0).then_some(&own));
        peak
    }

    /// Whether its sentence is still being sent, translated or played.
    pub(super) fn is_busy(&self) -> bool {
        let sending = self
            .direction
            .supervisor
            .as_ref()
            .is_some_and(|s| !matches!(s.route(), SendRoute::Discard));
        let backlog = self.direction.outbound.downlink().playback().backlog();
        self.direction.is_active()
            && (sending || self.direction.hears_speech() || !backlog.is_zero())
    }

    /// Takes the inbound direction's block (`cause`), or lifts it once that
    /// one works again: the key, the cap and the quota are the same for
    /// both, and only the inbound direction tries again past a quota.
    pub(super) fn follow_block(&mut self, cause: Option<BlockCause>) {
        let Some(supervisor) = self.direction.supervisor.as_mut() else {
            return;
        };
        let own = supervisor.block_cause();
        match cause {
            Some(cause) if own != Some(cause) => supervisor.restore_block(cause),
            Some(BlockCause::Quota) => supervisor.quota_retried_elsewhere(),
            Some(_) => {}
            None if self.mirrored.is_some() => supervisor.unblock(),
            None => return,
        }
        self.mirrored = cause;
        self.direction.refresh(&mut self.events);
    }

    /// Whether its session is open and works.
    pub(super) fn is_serving(&self) -> bool {
        is_serving(self.direction.state().snapshot().state)
    }

    /// Whether the service refuses its session; a session merely failing
    /// counts as refused only while another one works (`others_work`).
    pub(super) fn is_refused(&mut self, others_work: bool, now: Timestamp) -> bool {
        let Some(supervisor) = self.direction.supervisor.as_ref() else {
            return false;
        };
        if supervisor.block_cause().is_some() {
            return self.mirrored.is_none();
        }
        match supervisor.state() {
            SessionState::Backoff if others_work => {
                self.failing_since.get_or_insert(now);
            }
            // Trying again: not known yet.
            SessionState::Connecting if others_work => {}
            _ => self.failing_since = None,
        }
        self.failing_since
            .is_some_and(|since| now.saturating_duration_since(since) >= REFUSED_AFTER)
    }

    /// Installs a fresh supervisor, blocked by `carried`, the replaced
    /// one's block.
    pub(super) fn install_supervisor(
        &mut self,
        supervisor: Supervisor,
        carried: Option<BlockCause>,
        now: Timestamp,
    ) {
        if carried.is_none() {
            self.mirrored = None;
        }
        self.direction
            .install_supervisor(supervisor, carried, now, &mut self.events);
    }

    fn unblock(&mut self) {
        if let Some(supervisor) = self.direction.supervisor.as_mut()
            && supervisor.block_cause().is_some()
        {
            supervisor.unblock();
            self.direction.refresh(&mut self.events);
        }
    }
}

/// Whether a direction in `state` has a session that works.
pub(super) fn is_serving(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Streaming | SessionState::Idle | SessionState::Renewing | SessionState::Warm
    )
}

impl fmt::Debug for ExtraVoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtraVoice")
            .field("direction", &self.direction)
            .field("mirrored", &self.mirrored)
            .finish_non_exhaustive()
    }
}
