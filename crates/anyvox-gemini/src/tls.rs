//! TLS settings shared by the WebSocket and HTTP clients: rustls with the
//! `ring` provider and the Mozilla roots, without touching the process-wide
//! default provider.

use std::sync::{Arc, OnceLock};

use rustls::ClientConfig;
use rustls::crypto::CryptoProvider;

/// The `ring` provider. Deprecated in rustls 0.23.48 for lacking
/// post-quantum key exchange; `aws-lc-rs` would need a C toolchain on every
/// build machine. Revisit when rustls ships a pure-Rust post-quantum option.
pub(crate) fn crypto_provider() -> Arc<CryptoProvider> {
    static PROVIDER: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    #[allow(deprecated)]
    let make = || Arc::new(rustls::crypto::ring::default_provider());
    Arc::clone(PROVIDER.get_or_init(make))
}

/// rustls client settings for `wss://`, or `None` if the provider refuses
/// the default protocol versions (not expected).
pub(crate) fn client_config() -> Option<Arc<ClientConfig>> {
    static CONFIG: OnceLock<Option<Arc<ClientConfig>>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let roots =
                rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            ClientConfig::builder_with_provider(crypto_provider())
                .with_safe_default_protocol_versions()
                .ok()
                .map(|builder| {
                    Arc::new(builder.with_root_certificates(roots).with_no_client_auth())
                })
        })
        .clone()
}
