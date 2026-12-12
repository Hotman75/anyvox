//! One-shot answer to a command, for callers that must know the outcome
//! (the engine otherwise only reports through events).

use std::fmt;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

/// Sending end of a one-shot answer. Dropping it unanswered (the engine
/// stopped first) wakes the waiting side with an error.
pub struct Reply<T>(SyncSender<T>);

impl<T> Reply<T> {
    /// A reply and the receiver its answer arrives on.
    pub fn channel() -> (Self, Receiver<T>) {
        let (sender, receiver) = sync_channel(1);
        (Self(sender), receiver)
    }

    /// Answers; nothing happens if nobody waits any more.
    pub fn send(self, answer: T) {
        let _ = self.0.send(answer);
    }
}

impl<T> fmt::Debug for Reply<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Reply")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_reaches_the_receiver() {
        let (reply, receiver) = Reply::channel();
        reply.send(7);
        assert_eq!(receiver.recv(), Ok(7));
    }

    #[test]
    fn a_dropped_reply_wakes_the_receiver() {
        let (reply, receiver) = Reply::<u8>::channel();
        drop(reply);
        assert!(receiver.recv().is_err());
    }
}
