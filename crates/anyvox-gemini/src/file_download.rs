//! Download of a published file too large to be kept in memory, as a stream.
//!
//! No key and no header of the user's. Checking the content is the caller's
//! job: an address only says where a file is, never that it is the right one.

use std::io::Read;
use std::time::Duration;

use anyvox_core::error::ErrorCode;

use crate::endpoint::is_allowed;
use crate::http::{self, error_kind};

/// Content of the file at `url`, at most `max_bytes` long: `https://`, or
/// `http://` to the loopback host (a local server in tests). Redirections to
/// other `https://` addresses are followed: GitHub serves the files of a
/// release that way.
///
/// Blocking: call it from a background thread. Reading fails once nothing
/// has come for a while.
pub fn open_file(url: &str, max_bytes: u64) -> Result<Box<dyn Read + Send>, ErrorCode> {
    if !is_allowed(url, "https", "http") {
        return Err(ErrorCode::Protocol);
    }
    let https_only = is_allowed(url, "https", "https");
    let response = http::streaming_agent(STALL, https_only)
        .get(url)
        .call()
        .map_err(|error| {
            log::info!("file: download failed ({})", error_kind(&error));
            ErrorCode::Network
        })?;
    let status = response.status().as_u16();
    if status != 200 {
        log::info!("file: download answered with status {status}");
        return Err(ErrorCode::Network);
    }
    Ok(Box::new(
        response
            .into_body()
            .into_with_config()
            .limit(max_bytes)
            .reader(),
    ))
}

/// Longest silence of the server, at any stage.
const STALL: Duration = Duration::from_secs(20);
