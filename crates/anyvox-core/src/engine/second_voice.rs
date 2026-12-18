//! The second voice of the inbound direction: when two people speak at
//! once, what is heard goes through a [`SeparationLine`] and the second
//! person's voice is translated on its own ([`ExtraVoice`], see
//! `direction_split.rs`).

use crate::audio::block::AudioBlock;
use crate::config::volume::Volume;
use crate::engine::extra_voice::ExtraVoice;
use crate::ports::clock::Timestamp;
use crate::ports::separator::VoiceSeparator;
use crate::separation::line::{HeardBlock, SeparatedBlock, SeparationLine};
use crate::session::policy::Policy;

/// The second person's chain and the line telling the two voices apart.
#[derive(Debug)]
pub struct SecondVoice {
    pub(super) voice: ExtraVoice,
    line: Option<SeparationLine>,
    /// Since when the line no longer separates and waits to be emptied.
    pub(super) merged_since: Option<Timestamp>,
}

impl SecondVoice {
    /// A second voice without line nor session, played at `volume`.
    pub fn new(policy: &Policy, volume: Volume) -> Self {
        Self {
            voice: ExtraVoice::new(policy, volume),
            line: None,
            merged_since: None,
        }
    }

    /// Tells two voices apart from now on.
    pub(super) fn start(&mut self, separator: Box<dyn VoiceSeparator>, now: Timestamp) {
        self.line = Some(SeparationLine::new(separator));
        self.merged_since = None;
        self.voice.start(now);
    }

    /// Stops at once, dropping what is held back.
    pub(super) fn stop(&mut self, now: Timestamp) {
        self.line = None;
        self.merged_since = None;
        self.voice.stop(now);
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
}
