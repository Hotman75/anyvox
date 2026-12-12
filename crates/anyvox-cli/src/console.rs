//! Output to the terminal. Never audio, translated text or keys: only
//! counts, durations, device names and error codes.

use std::fmt;
use std::io::{self, Write};

/// Writes one line on standard output.
pub fn out(line: fmt::Arguments<'_>) {
    // A closed pipe is not worth failing the run for.
    let _ = writeln!(io::stdout().lock(), "{line}");
}

/// Writes one line on standard error.
pub fn err(line: fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr().lock(), "{line}");
}
