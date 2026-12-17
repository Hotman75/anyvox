//! The second voice of the inbound direction: when two people speak at
//! once, what is heard goes through a [`SeparationLine`] and the second
//! person's voice is translated by a direction of its own, without any
//! stream: the inbound direction hands it each block and plays what it
//! gives over its own translation (`direction_split.rs`).
//!
//! Its errors and state are never published: it is a help the inbound
//! direction does without when the service refuses it (`separation.rs`).

use std::fmt;
use std::time::Duration;

use crate::audio::block::AudioBlock;
use crate::audio::level::Level;
use crate::audio::voice_mix::VoiceMix;
use crate::config::volume::Volume;
use crate::engine::direction::{Events, OutboundDirection};
use crate::ports::clock::Timestamp;
use crate::ports::separator::VoiceSeparator;
use crate::separation::line::{HeardBlock, SeparatedBlock, SeparationLine};
use crate::session::action::SendRoute;
use crate::session::policy::Policy;
use crate::session::state::{BlockCause, SessionState};
use crate::session::supervisor::Supervisor;

/// How long the service may keep failing the second session while the first
/// one works before it counts as refused.
const REFUSED_AFTER: Duration = Duration::from_secs(5);

/// The second person's chain and the line telling the two voices apart.
pub struct SecondVoice {
    /// Its chain, which opens no stream.
    pub(super) direction: OutboundDirection,
    /// What its chain would tell: never published.
    pub(super) events: Events,
    line: Option<SeparationLine>,
    /// Since when the line no longer separates and waits to be emptied.
    pub(super) merged_since: Option<Timestamp>,
    /// Block taken from the inbound direction, not its own.
    mirrored: Option<BlockCause>,
    /// Since when its session fails while the inbound direction's works.
    failing_since: Option<Timestamp>,
    /// Peak of its voice in the block being processed.
    pub(super) heard_peak: f32,
    mix: VoiceMix,
}

impl SecondVoice {
    /// A second voice without line nor session, played at `volume`.
    pub fn new(policy: &Policy, volume: Volume) -> Self {
        Self {
            direction: OutboundDirection::inbound(policy, volume),
            events: Events::new(),
            line: None,
            merged_since: None,
            mirrored: None,
            failing_since: None,
            heard_peak: 0.0,
            mix: VoiceMix::new(),
        }
    }

    /// Tells two voices apart from now on. A refusal of the previous time
    /// is forgotten: the service is asked again.
    pub(super) fn start(&mut self, separator: Box<dyn VoiceSeparator>, now: Timestamp) {
        self.line = Some(SeparationLine::new(separator));
        self.merged_since = None;
        self.failing_since = None;
        if self.mirrored.is_none() {
            self.unblock();
        }
        self.direction.set_active(true, now, &mut self.events);
    }

    /// Stops at once, dropping what is held back.
    pub(super) fn stop(&mut self, now: Timestamp) {
        self.line = None;
        self.merged_since = None;
        self.failing_since = None;
        self.direction.set_active(false, now, &mut self.events);
    }

    /// Stops telling voices apart: everything is the first voice's, with
    /// the same delay until the line is emptied.
    pub(super) fn merge(&mut self, now: Timestamp) {
        if let Some(line) = self.line.as_mut()
            && !line.is_merged()
        {
            line.merge();
            self.merged_since = Some(now);
        }
    }

    /// The line, while there is one.
    pub(super) fn line(&self) -> Option<&SeparationLine> {
        self.line.as_ref()
    }

    /// Takes the line away, with what it still holds.
    pub(super) fn take_held(&mut self) -> Vec<HeardBlock> {
        self.merged_since = None;
        self.line
            .take()
            .map(|mut line| line.drain().collect())
            .unwrap_or_default()
    }

    /// Passes a block heard through the line; `None` while it fills up.
    /// Without a line the block is all the first voice's.
    pub(super) fn separate(&mut self, heard: HeardBlock) -> Option<SeparatedBlock> {
        match self.line.as_mut() {
            Some(line) => line.push(heard),
            None => Some(SeparatedBlock {
                start: heard.start,
                missing: heard.missing,
                voices: [heard.block, AudioBlock::silence()],
            }),
        }
    }

    /// Adds the block its chain just gave to `out`; returns its peak.
    pub(super) fn play_over(&mut self, out: &mut AudioBlock) -> f32 {
        let peak = Level::measure(self.direction.out.samples()).peak;
        let voice = (peak > 0.0).then_some(&self.direction.out);
        self.mix.apply(out, voice);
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

    /// Whether the service refuses its session while `first`, the inbound
    /// direction's session, works.
    pub(super) fn is_refused(&mut self, first: SessionState, now: Timestamp) -> bool {
        let Some(supervisor) = self.direction.supervisor.as_ref() else {
            return false;
        };
        if supervisor.block_cause().is_some() {
            return self.mirrored.is_none();
        }
        match supervisor.state() {
            SessionState::Backoff if is_serving(first) => {
                self.failing_since.get_or_insert(now);
            }
            // Trying again: not known yet.
            SessionState::Connecting if is_serving(first) => {}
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
fn is_serving(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Streaming | SessionState::Idle | SessionState::Renewing | SessionState::Warm
    )
}

impl fmt::Debug for SecondVoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecondVoice")
            .field("direction", &self.direction)
            .field("line", &self.line)
            .field("mirrored", &self.mirrored)
            .finish_non_exhaustive()
    }
}
