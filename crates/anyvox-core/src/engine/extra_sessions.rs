//! Sessions of the voices translated besides the inbound direction's own:
//! its language, each with its own voice.

use crate::config::voices::VoiceChoice;
use crate::engine::engine::Engine;
use crate::engine::extra_voice::ExtraVoice;
use crate::engine::people_split::EXTRA_PEOPLE;
use crate::ports::translation::SessionConfig;
use crate::session::state::BlockCause;
use crate::session::supervisor::Supervisor;

/// One of the other voices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Extra {
    /// The second person speaking at the same time.
    Second,
    /// A person of the conversation, by index among the extra voices.
    Person(usize),
}

impl Extra {
    fn all() -> impl Iterator<Item = Self> {
        std::iter::once(Self::Second).chain((0..EXTRA_PEOPLE).map(Self::Person))
    }
}

impl Engine {
    /// Creates or reconfigures the session of every other voice there is.
    pub(super) fn configure_extras(&mut self) {
        for extra in Extra::all() {
            self.configure_extra(extra, None, None);
        }
    }

    /// Creates or reconfigures the session of `extra`, if that voice exists
    /// and languages are known. `carried` and `previous` as for the
    /// directions' own sessions.
    pub(super) fn configure_extra(
        &mut self,
        extra: Extra,
        carried: Option<BlockCause>,
        previous: Option<Supervisor>,
    ) {
        let voice = self.extra_choice(extra);
        let Some(pair) = self.snapshot.settings.languages.as_ref() else {
            return;
        };
        let config = SessionConfig {
            target_language: pair.mine.clone(),
            voice,
        };
        let Some(current) = self.extra_mut(extra) else {
            return;
        };
        if let Some(supervisor) = current.direction.supervisor_mut() {
            supervisor.set_config(config);
            return;
        }
        let now = self.deps.clock.now();
        let supervisor = self.new_supervisor(config, previous);
        if let Some(current) = self.extra_mut(extra) {
            current.install_supervisor(supervisor, carried, now);
        }
    }

    /// Replaces the supervisor of every other voice, as the directions'
    /// ones.
    pub(super) fn renew_extras(&mut self, keep: impl Fn(BlockCause) -> bool) {
        for extra in Extra::all() {
            let Some(current) = self.extra_mut(extra) else {
                continue;
            };
            let previous = current.direction.take_supervisor();
            let cause = previous
                .as_ref()
                .and_then(Supervisor::block_cause)
                .filter(|cause| keep(*cause));
            self.configure_extra(extra, cause, previous);
        }
    }

    /// Passes the inbound direction's block on to the other voices: the
    /// key, the cap and the quota are the same for all.
    pub(super) fn share_block(&mut self) {
        let cause = self.inbound.supervisor_mut().and_then(|supervisor| {
            // One attempt past a quota for all: the others wait until the
            // inbound direction's own session works.
            let retrying = supervisor.is_retrying_quota();
            supervisor
                .block_cause()
                .or(retrying.then_some(BlockCause::Quota))
        });
        for extra in self.inbound.extras_mut() {
            extra.follow_block(cause);
        }
    }

    fn extra_choice(&self, extra: Extra) -> VoiceChoice {
        match extra {
            Extra::Second => self.snapshot.settings.voice_second.clone(),
            Extra::Person(index) => self.snapshot.people_voices[index + 1].clone(),
        }
    }

    fn extra_mut(&mut self, extra: Extra) -> Option<&mut ExtraVoice> {
        match extra {
            Extra::Second => self.inbound.second.as_deref_mut().map(|s| &mut s.voice),
            Extra::Person(index) => self
                .inbound
                .people
                .as_deref_mut()
                .map(|people| &mut people.extras[index]),
        }
    }
}
