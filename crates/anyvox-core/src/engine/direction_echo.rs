//! Echo screening of what a direction hears, before speech detection.
//!
//! - Outbound, in speaker mode: the microphone hears the inbound
//!   translation played on the loudspeakers; the [`MicGate`] closes it while
//!   that translation plays and a little after; in the "speak" mode it
//!   closes while the direction's own translation plays on a device.
//! - Inbound: the call brings back what we sent, played by the other side's
//!   loudspeakers 0.2 to 2 s later; the [`SelfEchoGuard`] recognises it
//!   against what the outbound direction played.
//!
//! A block judged to be echo is replaced with silence: nothing of it
//! reaches the session.
//!
//! [`MicGate`]: crate::echo::mic_gate::MicGate
//! [`SelfEchoGuard`]: crate::echo::self_echo::SelfEchoGuard

use crate::audio::block::AudioBlock;
use crate::config::direction::Direction;
use crate::echo::envelope::EchoEnvelope;
use crate::echo::features::BlockFeatures;
use crate::engine::direction::{ECHO_FLOOR, OutboundDirection};

impl OutboundDirection {
    /// Replaces `block`, just heard, with silence if it is echo of what the
    /// other direction played (`other_played`).
    pub(super) fn screen_echo(&mut self, block: &mut AudioBlock, other_played: &EchoEnvelope) {
        let heard = BlockFeatures::measure(block.samples());
        let echo = match self.direction {
            Direction::Outbound => self.mic_gate.is_closed_by(other_played, &self.played),
            Direction::Inbound => self.echo_guard.is_echo(heard, other_played),
        };
        if echo {
            if heard.level >= ECHO_FLOOR {
                self.echo_blocks = self.echo_blocks.saturating_add(1);
            }
            *block = AudioBlock::silence();
        }
    }
}
