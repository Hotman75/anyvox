//! `two-way`: plays one WAV file as the microphone and another as the call
//! application through the full two-way engine, translated by the local
//! fake server, and saves what goes to the call and what the user hears.
//!
//! Both files start together once the engine reports translation on. No
//! device is involved: the cable and the headphones are recording sinks.
//! The command fails if the engine reported an error during the run.
//!
//! ```text
//! anyvox-cli two-way --mic mine.wav --call theirs.wav --sent sent.wav --heard heard.wav --languages fr:en
//! ```

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::connection::ConnectionQuality;
use anyvox_core::api::snapshot::DirectionSnapshot;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::settings::Settings;
use anyvox_core::engine::engine::EngineDeps;
use anyvox_core::engine::worker;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::app_volume::NoAppVolume;
use anyvox_core::ports::clock::MonotonicClock;
use anyvox_core::ports::volume_restore::NoVolumeRestore;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::memory_settings::MemorySettingsStore;
use anyvox_testkit::wav::{read_wav, write_wav};

use crate::args::TwoWayArgs;
use crate::catalog::RunVirtualMic;
use crate::cmd::CommandError;
use crate::cmd::run::wait_for_translation;
use crate::console;
use crate::file_audio::Recording;
use crate::replay_gate::ReplayGate;
use crate::report::Report;
use crate::service::LocalService;
use crate::two_way_catalog::{FILE_CALL, TwoWayCatalog};

/// Reads a 48 kHz WAV file as mono samples.
fn read_input(path: &Path) -> Result<Arc<[f32]>, CommandError> {
    let wav = read_wav(path)?;
    if wav.sample_rate != INTERNAL_SAMPLE_RATE {
        return Err(format!(
            "{} must be sampled at {INTERNAL_SAMPLE_RATE} Hz (found {} Hz)",
            path.display(),
            wav.sample_rate
        )
        .into());
    }
    Ok(wav.samples.into())
}

fn seconds(samples: usize) -> f64 {
    samples as f64 / f64::from(INTERNAL_SAMPLE_RATE)
}

fn quality(connection: ConnectionQuality) -> String {
    match connection {
        ConnectionQuality::Normal => "normal".to_owned(),
        ConnectionQuality::Weak => "weak".to_owned(),
        ConnectionQuality::Unavailable(cause) => format!("unavailable ({})", cause.as_str()),
    }
}

/// Prints one direction's counters (counts and codes only).
fn print_direction(name: &str, recorded: usize, direction: &DirectionSnapshot) {
    console::out(format_args!(
        "{name}: output {:.2} s, median latency {}, lost translation blocks {}, \
         dropped outgoing chunks {}, send refusals {}, connection {}",
        seconds(recorded),
        direction
            .median_latency
            .map_or_else(|| "none".to_owned(), |m| format!("{} ms", m.as_millis())),
        direction.dropped_translation,
        direction.dropped_outgoing,
        direction.send_errors,
        quality(direction.connection),
    ));
}

/// Runs the two-way translation of `args.mic` and `args.call`.
pub fn run(args: &TwoWayArgs) -> Result<(), CommandError> {
    let mic = read_input(&args.mic)?;
    let call = read_input(&args.call)?;
    let longest = Duration::from_secs_f64(seconds(mic.len().max(call.len())));

    let service = LocalService::start(args.latency)?;
    let gate = ReplayGate::new();
    let sent = Recording::default();
    let heard = Recording::default();
    let catalog = Arc::new(TwoWayCatalog::new(
        Arc::clone(&mic),
        Arc::clone(&call),
        gate.clone(),
        sent.clone(),
        heard.clone(),
    ));
    let settings = Settings {
        languages: Some(args.languages.clone()),
        call_app: Some(AppId::new(FILE_CALL)),
        inbound_enabled: true,
        ..Settings::default()
    };
    let deps = EngineDeps {
        clock: Arc::new(MonotonicClock::new()),
        connector: service.connector(),
        devices: catalog.clone(),
        apps: catalog,
        virtual_mic: Arc::new(RunVirtualMic::File),
        keys: service.key_vault(),
        active_key: service.active_key(),
        settings: Arc::new(MemorySettingsStore::with(settings)),
        app_volume: Arc::new(NoAppVolume),
        volume_restore: Arc::new(NoVolumeRestore),
    };

    let (handle, events, worker) = worker::spawn(deps, Policy::default())?;
    handle.send(EngineCommand::SetTranslationEnabled(true));
    let mut report = Report::default();
    wait_for_translation(&events, &mut report)?;
    gate.open();
    let deadline = Instant::now() + longest + args.tail;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left) {
            Ok(event) => report.record(&event),
            Err(RecvTimeoutError::Timeout) => break,
            Err(RecvTimeoutError::Disconnected) => return Err("the engine stopped".into()),
        }
    }
    let snapshot = handle.snapshot();
    // Shuts the engine down (sessions closed) before collecting the output.
    drop(worker);
    let sent_samples = sent.samples();
    let heard_samples = heard.samples();
    write_wav(&args.sent, INTERNAL_SAMPLE_RATE, &sent_samples)?;
    write_wav(&args.heard, INTERNAL_SAMPLE_RATE, &heard_samples)?;

    let connections = service.connections();
    console::out(format_args!(
        "microphone {:.2} s, call {:.2} s, sessions {}",
        seconds(mic.len()),
        seconds(call.len()),
        connections.len()
    ));
    print_direction("to the call", sent_samples.len(), &snapshot.outbound);
    print_direction("to the user", heard_samples.len(), &snapshot.inbound);
    let codes = report.error_codes();
    if !codes.is_empty() {
        console::out(format_args!("errors: {}", codes.join(", ")));
    }
    if connections.is_empty() {
        return Err("no session reached the local server".into());
    }
    if report.has_errors() {
        return Err("the engine reported errors during the run".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyvox_core::api::connection::UnavailableCause;

    use super::*;

    #[test]
    fn qualities_are_codes() {
        assert_eq!(quality(ConnectionQuality::Normal), "normal");
        assert_eq!(quality(ConnectionQuality::Weak), "weak");
        assert_eq!(
            quality(ConnectionQuality::Unavailable(UnavailableCause::Quota)),
            "unavailable (quota)"
        );
    }
}
