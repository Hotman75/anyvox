//! The real updater plugin against a local server. The files are signed by a
//! key made in memory for each test. The payload is not a program: the
//! plugin refuses it just before stopping the application.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use anyvox_desktop::updates::UpdateError;
use anyvox_desktop::updates::plugin_source::PluginSource;
use anyvox_desktop::updates::source::{Offer, UpdateSource};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use minisign::{KeyAlgorithm, KeyPair};
use serde_json::{Value, json};
use tauri::App;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

const PAYLOAD: &[u8] = b"Not an installer: for the tests only.";

/// Answers each path with its file, anything else with 404.
fn serve(listener: TcpListener, files: HashMap<&'static str, Vec<u8>>) {
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = answer(stream, &files);
        }
    });
}

fn answer(mut stream: TcpStream, files: &HashMap<&'static str, Vec<u8>>) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let request = lines.next().transpose()?.unwrap_or_default();
    for line in lines {
        if line?.is_empty() {
            break;
        }
    }
    let path = request.split(' ').nth(1).unwrap_or_default();
    let (status, body) = match files.get(path) {
        Some(body) => ("200 OK", body.as_slice()),
        None => ("404 Not Found", &b""[..]),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
}

/// What the server announces and gives.
struct Release {
    version: &'static str,
    /// Version written in the signature, as the Tauri CLI does.
    signed_version: Option<&'static str>,
    /// File given, when not the one signed; `None` inside for a 404.
    replaced: Option<Option<&'static [u8]>>,
    /// Whether the signature comes from a key the application does not know.
    foreign_key: bool,
}

impl Default for Release {
    fn default() -> Self {
        Self {
            version: "9.0.0",
            signed_version: Some("9.0.0"),
            replaced: None,
            foreign_key: false,
        }
    }
}

fn new_key() -> KeyPair {
    KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap()
}

/// Signature of the payload, in the form of the Tauri CLI.
fn sign(key: &KeyPair, version: Option<&str>) -> String {
    let mut comment = "timestamp:1700000000\tfile:setup.exe".to_owned();
    if let Some(version) = version {
        comment.push_str("\tversion:");
        comment.push_str(version);
    }
    let signature = minisign::sign(
        Some(&key.pk),
        &key.sk,
        Cursor::new(PAYLOAD),
        Some(&comment),
        Some("signature from a test"),
    )
    .unwrap();
    STANDARD.encode(signature.into_string())
}

struct Rig {
    source: PluginSource<MockRuntime>,
    stopped: Arc<AtomicBool>,
    _app: App<MockRuntime>,
}

impl Rig {
    /// The application, version 1.0.0, trusting `key` and looking for
    /// updates at `address`.
    fn at(address: &str, key: &KeyPair) -> Self {
        let mut context = mock_context(noop_assets());
        context.package_info_mut().version = "1.0.0".parse().unwrap();
        // The rules of the application, with the address and key of the test.
        let mut updater = shipped_config();
        updater["endpoints"] = json!([format!("http://{address}/latest.json")]);
        updater["pubkey"] = json!(STANDARD.encode(key.pk.to_box().unwrap().to_string()));
        updater["dangerousInsecureTransportProtocol"] = json!(true);
        context
            .config_mut()
            .plugins
            .0
            .insert("updater".to_owned(), updater);
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        let stopped = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stopped);
        let source = PluginSource::new(app.handle().clone(), move || {
            flag.store(true, Ordering::Release);
        });
        Self {
            source,
            stopped,
            _app: app,
        }
    }

    fn publishing(release: &Release) -> Self {
        let key = new_key();
        let signature = if release.foreign_key {
            sign(&new_key(), release.signed_version)
        } else {
            sign(&key, release.signed_version)
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let manifest = json!({
            "version": release.version,
            "platforms": {
                "windows-x86_64": {
                    "url": format!("http://{address}/setup.exe"),
                    "signature": signature,
                },
            },
        });
        let mut files = HashMap::from([("/latest.json", manifest.to_string().into_bytes())]);
        if let Some(payload) = release.replaced.unwrap_or(Some(PAYLOAD)) {
            files.insert("/setup.exe", payload.to_vec());
        }
        serve(listener, files);
        Self::at(&address, &key)
    }

    fn offer(&self) -> Arc<dyn Offer> {
        self.source.check().unwrap().expect("an update")
    }

    fn download(&self) -> Result<Vec<u8>, UpdateError> {
        self.offer().download(&mut |_, _| ())
    }
}

/// `plugins.updater` of the application.
fn shipped_config() -> Value {
    let config: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    config["plugins"]["updater"].clone()
}

#[test]
fn the_application_only_trusts_https_and_signed_versions() {
    let config = shipped_config();
    assert_eq!(config["requireSignedVersion"], json!(true));
    let endpoints = config["endpoints"].as_array().unwrap();
    assert!(!endpoints.is_empty());
    for endpoint in endpoints {
        assert!(endpoint.as_str().unwrap().starts_with("https://"));
    }
    for forbidden in [
        "allowDowngrades",
        "dangerousInsecureTransportProtocol",
        "dangerousAcceptInvalidCerts",
        "dangerousAcceptInvalidHostnames",
    ] {
        assert!(config.get(forbidden).is_none(), "{forbidden}");
    }
}

#[test]
fn a_signed_update_is_downloaded_with_its_progress() {
    let rig = Rig::publishing(&Release::default());
    let offer = rig.offer();
    assert_eq!(offer.version(), "9.0.0");
    let mut last = None;
    let installer = offer
        .download(&mut |received, total| last = Some((received, total)))
        .unwrap();
    assert_eq!(installer, PAYLOAD);
    let size = PAYLOAD.len() as u64;
    assert_eq!(last, Some((size, Some(size))));
}

#[test]
fn a_file_that_is_no_installer_does_not_stop_the_application() {
    let rig = Rig::publishing(&Release::default());
    let offer = rig.offer();
    let installer = offer.download(&mut |_, _| ()).unwrap();
    assert_eq!(offer.install(installer), Err(UpdateError::Failed));
    assert!(!rig.stopped.load(Ordering::Acquire));
}

#[test]
fn an_older_or_equal_version_is_not_offered() {
    for version in ["0.9.0", "1.0.0"] {
        let rig = Rig::publishing(&Release {
            version,
            ..Release::default()
        });
        assert!(rig.source.check().unwrap().is_none(), "{version}");
    }
}

#[test]
fn a_file_changed_after_signing_is_refused() {
    let rig = Rig::publishing(&Release {
        replaced: Some(Some(b"Something else.")),
        ..Release::default()
    });
    assert_eq!(rig.download(), Err(UpdateError::Untrusted));
}

#[test]
fn a_file_changed_after_the_download_is_refused() {
    let rig = Rig::publishing(&Release::default());
    let installed = rig.offer().install(b"Something else.".to_vec());
    assert_eq!(installed, Err(UpdateError::Untrusted));
    assert!(!rig.stopped.load(Ordering::Acquire));
}

#[test]
fn a_file_signed_by_another_key_is_refused() {
    let rig = Rig::publishing(&Release {
        foreign_key: true,
        ..Release::default()
    });
    assert_eq!(rig.download(), Err(UpdateError::Untrusted));
}

#[test]
fn a_signed_file_announced_under_another_version_is_refused() {
    let rig = Rig::publishing(&Release {
        version: "9.1.0",
        ..Release::default()
    });
    assert_eq!(rig.download(), Err(UpdateError::Untrusted));
}

#[test]
fn a_signature_without_version_is_refused() {
    let rig = Rig::publishing(&Release {
        signed_version: None,
        ..Release::default()
    });
    assert_eq!(rig.download(), Err(UpdateError::Untrusted));
}

#[test]
fn no_release_fails_and_a_missing_file_or_closed_server_is_unreachable() {
    let key = new_key();
    let missing = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = missing.local_addr().unwrap().to_string();
    serve(missing, HashMap::new());
    let checked = Rig::at(&address, &key).source.check();
    assert_eq!(checked.err(), Some(UpdateError::Failed));

    let rig = Rig::publishing(&Release {
        replaced: Some(None),
        ..Release::default()
    });
    assert_eq!(rig.download(), Err(UpdateError::Unreachable));

    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = closed.local_addr().unwrap().to_string();
    drop(closed);
    let checked = Rig::at(&address, &key).source.check();
    assert_eq!(checked.err(), Some(UpdateError::Unreachable));
}
