//! The key appears in no log line (at any level, from any crate) and in no
//! event or error.

mod common;

use std::sync::Mutex;

use anyvox_core::config::languages::LanguageCode;
use anyvox_core::config::voices::VoiceName;
use anyvox_core::ports::text_translation::{TextTranslation, TypedText};
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_core::ports::voice_preview::VoicePreview;
use anyvox_fake_gemini::{FakeConfig, Scenario};
use anyvox_gemini::{GeminiTextTranslation, GeminiVoiceCatalog, GeminiVoicePreview};
use common::*;

/// Distinctive key, searched for in every captured line.
const SECRET: &str = "zz-redaction-probe-7f3a91c2e8";
/// Distinctive sentence of the voice preview, searched for as well.
const SENTENCE: &str = "redaction sentence probe";

struct Capture(Mutex<Vec<String>>);

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        let line = format!("{} {} {:?}", record.level(), record.target(), record.args());
        self.0.lock().unwrap().push(line);
    }

    fn flush(&self) {}
}

static CAPTURE: Capture = Capture(Mutex::new(Vec::new()));

#[test]
fn key_never_reaches_logs_events_or_errors() {
    // Third-party crates log raw requests and frames at trace level; this
    // crate caps logging at debug for the whole binary.
    assert!(log::STATIC_MAX_LEVEL <= log::LevelFilter::Debug);
    log::set_logger(&CAPTURE).unwrap();
    log::set_max_level(log::LevelFilter::Trace);

    let mut seen = Vec::new();

    // Accepted key: full session, then voice list.
    let harness = Harness::with_config(FakeConfig::new(SECRET));
    let mut session = harness.open(MemorySecrets::with_key(SECRET));
    session.ready();
    session.pair.tx.send_audio(&[9; 16_000]).unwrap();
    session.pair.tx.end_audio_stream().unwrap();
    let catalog = GeminiVoiceCatalog::with_settings(
        MemorySecrets::with_key(SECRET),
        harness.endpoint(),
        &fast_config(),
    );
    seen.push(format!("{:?}", catalog.list_prebuilt()));
    seen.push(format!(
        "{catalog:?} {:?}",
        harness.connector(MemorySecrets::with_key(SECRET))
    ));
    // Voice preview: one accepted, one refused.
    let preview = GeminiVoicePreview::with_settings(
        MemorySecrets::with_key(SECRET),
        harness.endpoint(),
        &fast_config(),
    );
    for voice in ["FakeVoiceA", "Nobody"] {
        let said = preview.speak(&VoiceName::new(voice).unwrap(), SENTENCE);
        seen.push(format!(
            "{preview:?} {:?}",
            said.map(|samples| samples.len())
        ));
    }
    // Typed text: one translated, one the model does not answer for.
    for (key, text) in [(SECRET, SENTENCE), ("other", SENTENCE)] {
        let translation = GeminiTextTranslation::with_settings(
            MemorySecrets::with_key(key),
            harness.endpoint(),
            &fast_config(),
        );
        let typed = TypedText {
            text: text.into(),
            from: LanguageCode::new("fr").unwrap(),
            into: LanguageCode::new("en").unwrap(),
        };
        let answer = translation.translate(&typed);
        seen.push(format!("{translation:?} {typed:?} {answer:?}"));
    }
    session.pair.tx.close();
    seen.extend(session.until_closed().iter().map(|e| format!("{e:?}")));

    // Refused key: closure, then voice list error.
    let refusing = Harness::start(Scenario::normal(), anyvox_fake_gemini::TimeScale::REAL_TIME);
    let mut session = refusing.open(MemorySecrets::with_key(SECRET));
    seen.extend(session.until_closed().iter().map(|e| format!("{e:?}")));
    let catalog = GeminiVoiceCatalog::with_settings(
        MemorySecrets::with_key(SECRET),
        refusing.endpoint(),
        &fast_config(),
    );
    seen.push(format!("{:?}", catalog.list_prebuilt()));

    // Refused upgrade.
    let rejecting = Harness::start(
        Scenario::handshake_rejected(403),
        anyvox_fake_gemini::TimeScale::REAL_TIME,
    );
    let mut session = rejecting.open(MemorySecrets::with_key(SECRET));
    seen.extend(session.until_closed().iter().map(|e| format!("{e:?}")));

    drop((harness, refusing, rejecting));
    let logs = CAPTURE.0.lock().unwrap().clone();
    assert!(
        logs.iter()
            .any(|line| line.contains("gemini: session ready")),
        "the logger captured nothing"
    );
    for line in logs.iter().chain(&seen) {
        assert!(!line.contains(SECRET), "key leaked: {line}");
        assert!(!line.contains(SENTENCE), "sentence leaked: {line}");
    }
}
