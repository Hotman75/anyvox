//! `capture-app`: records one application into a WAV file.

use std::thread;
use std::time::{Duration, Instant};

use anyvox_audio_win::WasapiAppCatalog;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::ports::app_audio::{AppAudioCatalog, AppAudioInfo};
use anyvox_core::ports::source::AudioSource;
use anyvox_testkit::wav::write_wav;

use crate::args::CaptureAppArgs;
use crate::cmd::CommandError;
use crate::console;

/// Wait between two reads of the capture.
const READ_STEP: Duration = Duration::from_millis(20);

/// The application asked for: by identifier, or else by name (both
/// case-insensitive). A name shared by several applications is refused.
pub fn find_app<'a>(apps: &'a [AppAudioInfo], query: &str) -> Result<&'a AppAudioInfo, String> {
    let query = query.trim();
    if let Some(app) = apps
        .iter()
        .find(|app| app.id.as_str().eq_ignore_ascii_case(query))
    {
        return Ok(app);
    }
    let wanted = query.to_lowercase();
    let mut named = apps
        .iter()
        .filter(|app| app.display_name.to_lowercase() == wanted);
    match (named.next(), named.next()) {
        (Some(app), None) => Ok(app),
        (Some(_), Some(_)) => Err(format!(
            "several applications are named {query}: give its identifier (see `apps`)"
        )),
        (None, _) => Err(format!(
            "no application with an audio session matches {query} (see `apps`)"
        )),
    }
}

/// Records the application for the requested length and writes the file.
pub fn run(args: &CaptureAppArgs) -> Result<(), CommandError> {
    let catalog = WasapiAppCatalog::new()?;
    if !catalog.is_supported() {
        return Err("per-application capture is not available on this system".into());
    }
    let apps = catalog.list()?;
    let app = find_app(&apps, &args.app)?;
    let mut capture = catalog.open_app_capture(&app.id)?;
    console::out(format_args!(
        "recording {} for {} s",
        app.display_name,
        args.length.as_secs()
    ));

    let mut samples = Vec::with_capacity(INTERNAL_SAMPLE_RATE as usize * 2);
    let mut block = vec![0.0_f32; INTERNAL_SAMPLE_RATE as usize / 10];
    let mut silent_reads = 0_u64;
    let mut reads = 0_u64;
    let started = Instant::now();
    while started.elapsed() < args.length {
        thread::sleep(READ_STEP);
        loop {
            let read = capture.read(&mut block);
            if read == 0 {
                break;
            }
            samples.extend_from_slice(&block[..read]);
        }
        reads += 1;
        if capture.status().silent {
            silent_reads += 1;
        }
    }
    write_wav(&args.output, INTERNAL_SAMPLE_RATE, &samples)?;

    let status = capture.status();
    let health = capture.health();
    console::out(format_args!(
        "wrote {:.2} s ({} samples); silent {} % of the time; attached at the end: {}; \
         reattachments: {}; state: {:?}; glitched samples: {}",
        samples.len() as f64 / f64::from(INTERNAL_SAMPLE_RATE),
        samples.len(),
        silent_reads * 100 / reads.max(1),
        status.attached,
        status.reattachments,
        health.state,
        health.glitched_samples
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyvox_core::ports::app_audio::AppId;

    use super::*;

    fn app(id: &str, name: &str) -> AppAudioInfo {
        AppAudioInfo {
            id: AppId::new(id),
            display_name: name.to_owned(),
            is_browser: false,
        }
    }

    #[test]
    fn finds_by_identifier_then_by_name() {
        let apps = [
            app(r"c:\apps\player.exe", "Player"),
            app(r"c:\apps\other.exe", "Other"),
        ];
        assert_eq!(
            find_app(&apps, r"C:\Apps\Player.exe").map(|a| a.id.as_str()),
            Ok(r"c:\apps\player.exe")
        );
        assert_eq!(
            find_app(&apps, " other ").map(|a| a.id.as_str()),
            Ok(r"c:\apps\other.exe")
        );
        assert!(find_app(&apps, "missing").is_err());
    }

    #[test]
    fn a_shared_name_is_ambiguous() {
        let apps = [
            app(r"c:\one\player.exe", "Player"),
            app(r"c:\two\player.exe", "Player"),
        ];
        assert!(find_app(&apps, "player").is_err());
        assert!(find_app(&apps, r"c:\two\player.exe").is_ok());
    }
}
