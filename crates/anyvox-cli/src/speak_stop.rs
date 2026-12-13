//! Stopping `speak` with the real microphone: the Enter key.

use std::io::BufRead;
use std::sync::mpsc::{Receiver, channel};

/// Receives one message when a line is read on standard input (or when it
/// closes). Without a console that reads, the run only stops with `--secs`.
pub fn enter_pressed() -> Receiver<()> {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        if std::io::stdin()
            .lock()
            .read_line(&mut line)
            .is_ok_and(|n| n > 0)
        {
            let _ = sender.send(());
        }
    });
    receiver
}
