//! Log file with rotation.
//!
//! Lines go to `anyvox.log` in the folder given at start-up; the file is
//! rotated at [`rotating_file::MAX_BYTES`]. Anyvox's own crates log from
//! `info` (`debug` in debug builds), every other crate from `warn` only, so
//! no dependency can write request headers or payloads. What Anyvox logs is
//! limited to states, durations and codes: never audio, translated text nor
//! the API key. A panic logs its thread and location, not its message.

mod filter;
pub mod rotating_file;
mod timestamp;

use std::fmt::Write as _;
use std::panic;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use log::{Log, Metadata, Record};

use crate::logging::rotating_file::RotatingFile;

/// Name of the current log file.
pub const FILE_NAME: &str = "anyvox.log";

struct FileLogger {
    file: Mutex<RotatingFile>,
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        filter::enabled(metadata.target(), metadata.level())
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let mut line = String::new();
        let _ = writeln!(
            line,
            "{} {:<5} {}: {}",
            timestamp::utc(SystemTime::now()),
            record.level(),
            record.target(),
            record.args()
        );
        self.file
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .write_line(line.as_bytes());
    }

    fn flush(&self) {
        self.file
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .flush();
    }
}

/// Log folder used when the data folder cannot be found: under the
/// temporary folder, so a failed start still leaves a trace.
pub fn fallback_dir() -> PathBuf {
    std::env::temp_dir().join("Anyvox").join("logs")
}

/// Starts logging to `dir` (created if needed). Without a folder, or if a
/// logger is already set, nothing is logged. Also logs panics.
pub fn init(dir: Option<PathBuf>) {
    let Some(dir) = dir else { return };
    let logger = FileLogger {
        file: Mutex::new(RotatingFile::new(dir.join(FILE_NAME))),
    };
    if log::set_logger(Box::leak(Box::new(logger))).is_err() {
        return;
    }
    log::set_max_level(filter::MAX_LEVEL);
    install_panic_hook();
}

/// Logs where a panic happened (its message may hold anything), then runs
/// the previous hook.
fn install_panic_hook() {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let location = info
            .location()
            .map(|at| format!("{}:{}", at.file(), at.line()))
            .unwrap_or_default();
        log::error!(
            "panic in thread {} at {location}",
            thread.name().unwrap_or("unnamed")
        );
        log::logger().flush();
        previous(info);
    }));
}
