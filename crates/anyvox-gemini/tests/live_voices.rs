//! Manual check of the voice list and of one voice preview against the real
//! service. Ignored by default: it needs a key and says one short sentence.
//!
//! PowerShell (`ANYVOX_VOICE` is optional: an id of the list to try):
//! ```text
//! $env:GEMINI_API_KEY = Read-Host -MaskInput "Gemini API key"
//! cargo test -p anyvox-gemini --test live_voices -- --ignored --nocapture
//! Remove-Item Env:GEMINI_API_KEY
//! ```

#![expect(clippy::print_stdout, reason = "a manual check reports to its user")]

mod common;

use anyvox_core::config::voice_info::VoiceInfo;
use anyvox_core::config::voices::VoiceName;
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_core::ports::voice_preview::VoicePreview;
use anyvox_gemini::{GeminiVoiceCatalog, GeminiVoicePreview};
use common::*;

#[test]
#[ignore = "real service: needs GEMINI_API_KEY and consumes a little of it"]
fn real_voice_list_and_one_preview() {
    let key = std::env::var("GEMINI_API_KEY").expect("set GEMINI_API_KEY to run this test");
    let voices = GeminiVoiceCatalog::new(MemorySecrets::with_key(&key))
        .list_voices()
        .expect("voice list");
    let filled = |field: fn(&VoiceInfo) -> &Option<String>| {
        voices.iter().filter(|voice| field(voice).is_some()).count()
    };
    println!("{} voices; details present on:", voices.len());
    println!("  display_name  {}", filled(|voice| &voice.display_name));
    println!("  language_code {}", filled(|voice| &voice.language_code));
    println!("  accent        {}", filled(|voice| &voice.accent));
    println!("  gender        {}", filled(|voice| &voice.gender));
    println!("  pitch         {}", filled(|voice| &voice.pitch));
    println!("  description   {}", filled(|voice| &voice.description));

    let voice = std::env::var("ANYVOX_VOICE")
        .ok()
        .and_then(VoiceName::new)
        .or_else(|| voices.last().map(|voice| voice.name.clone()))
        .expect("a voice");
    let said = GeminiVoicePreview::new(MemorySecrets::with_key(&key)).speak(&voice, "Hello.");
    println!(
        "preview with {}: {:?}",
        voice.as_str(),
        said.as_ref().map(|samples| samples.len())
    );
    assert!(said.is_ok());
}
