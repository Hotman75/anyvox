//! Blocking HTTPS agent shared by the voice list and the language catalog
//! download: rustls with the `ring` provider and the Mozilla roots, no
//! redirection followed, HTTP error statuses returned as answers.

use std::time::Duration;

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::tls;

/// Agent whose whole request (connect, send, read) ends within `timeout`.
pub(crate) fn agent(timeout: Duration) -> Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(tls::crypto_provider())
        .build();
    Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .tls_config(tls)
        .build()
        .new_agent()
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
