//! Options of `capture-app`.

use std::path::PathBuf;
use std::time::Duration;

use super::{ArgsError, error, parse_number};

/// Length of an application recording by `capture-app`, by default.
pub(super) const DEFAULT_CAPTURE_SECS: u64 = 10;

/// Options of `capture-app`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureAppArgs {
    /// Identifier or display name of the application.
    pub app: String,
    /// Output WAV file.
    pub output: PathBuf,
    /// Recording length.
    pub length: Duration,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<CaptureAppArgs, ArgsError> {
    let mut app = None;
    let mut output = None;
    let mut secs = DEFAULT_CAPTURE_SECS;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| error(format!("missing value after {flag}")))
        };
        match flag.as_str() {
            "--app" => app = Some(value()?),
            "--output" => output = Some(PathBuf::from(value()?)),
            "--secs" => secs = parse_number(&flag, &value()?)?,
            _ => return Err(error(format!("unknown option: {flag}"))),
        }
    }
    if secs == 0 {
        return Err(error("--secs must be at least 1"));
    }
    Ok(CaptureAppArgs {
        app: app.ok_or_else(|| error("--app is required"))?,
        output: output.ok_or_else(|| error("--output is required"))?,
        length: Duration::from_secs(secs),
    })
}
