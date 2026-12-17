//! Blocking HTTPS agents: rustls with the `ring` provider and the Mozilla
//! roots, HTTP error statuses returned as answers. [`agent`] follows no
//! redirection: its requests may hold the key.

use std::time::Duration;

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::tls;

/// Redirections followed for a file: GitHub makes one.
const FILE_REDIRECTS: u32 = 3;

/// Agent whose whole request (connect, send, read) ends within `timeout`.
pub(crate) fn agent(timeout: Duration) -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .tls_config(tls_config())
        .build()
        .new_agent()
}

/// Agent for a file of any size, sent without any key: each step ends within
/// `stall`, the whole may take longer.
pub(crate) fn streaming_agent(stall: Duration, https_only: bool) -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        .https_only(https_only)
        .max_redirects(FILE_REDIRECTS)
        .timeout_resolve(Some(stall))
        .timeout_connect(Some(stall))
        .timeout_recv_response(Some(stall))
        .timeout_per_read(Some(stall))
        .tls_config(tls_config())
        .build()
        .new_agent()
}

fn tls_config() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(tls::crypto_provider())
        .build()
}

/// Kind of a transport failure, without any detail that could hold a URL
/// or a header.
pub(crate) fn error_kind(error: &ureq::Error) -> &'static str {
    match error {
        ureq::Error::Timeout(_) => "timeout",
        ureq::Error::HostNotFound => "host not found",
        ureq::Error::ConnectionFailed => "connection failed",
        ureq::Error::Io(_) => "i/o",
        ureq::Error::Tls(_) => "tls",
        _ => "other",
    }
}
