//! Sessions of the voices translated besides the inbound direction's own:
//! its language, each with its own voice.

use crate::engine::engine::Engine;
use crate::engine::extra_voice::ExtraVoice;
use crate::engine::people_split::EXTRA_PEOPLE;
use crate::ports::translation::SessionConfig;
use crate::session::state::BlockCause;
use crate::session::supervisor::Supervisor;

impl Engine {
    /// Creates or reconfigures the session of every other voice there is.
    pub(super) fn configure_extras(&mut self) {
        for index in 0..EXTRA_PEOPLE {
            self.configure_extra(index, None, None);
        }
    }

    /// Creates or reconfigures the session of the other voice `index`, if it
    /// exists and languages are known. `carried` and `previous` as for the
    /// directions' own sessions.
    fn configure_extra(
        &mut self,
        index: usize,
        carried: Option<BlockCause>,
        previous: Option<Supervisor>,
    ) {
        let Some(pair) = self.snapshot.settings.languages.as_ref() else {
            return;
        };
        let config = SessionConfig {
            target_language: pair.mine.clone(),
            voice: self.snapshot.people_voices[index + 1].clone(),
        };
        let Some(current) = self.extra_mut(index) else {
            return;
        };
        if let Some(supervisor) = current.direction.supervisor_mut() {
            supervisor.set_config(config);
            return;
        }
        let now = self.deps.clock.now();
        let supervisor = self.new_supervisor(config, previous);
        if let Some(current) = self.extra_mut(index) {
            current.install_supervisor(supervisor, carried, now);
        }
    }

    /// Replaces the supervisor of every other voice, as the directions'
    /// ones.
    pub(super) fn renew_extras(&mut self, keep: impl Fn(BlockCause) -> bool) {
        for index in 0..EXTRA_PEOPLE {
            let Some(current) = self.extra_mut(index) else {
                continue;
            };
            let previous = current.direction.take_supervisor();
            let cause = previous
                .as_ref()
                .and_then(Supervisor::block_cause)
                .filter(|cause| keep(*cause));
            self.configure_extra(index, cause, previous);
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

    fn extra_mut(&mut self, index: usize) -> Option<&mut ExtraVoice> {
        let people = self.inbound.people.as_deref_mut()?;
        people.extras.get_mut(index)
    }
}
