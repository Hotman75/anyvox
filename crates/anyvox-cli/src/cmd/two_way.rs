//! `two-way`: plays one WAV file as the microphone and another as the call
//! application (or captures a real application by process) through the full
//! two-way engine, translated by the local fake server, and saves what goes
//! to the call and what the user hears.
//!
//! Both files start together once the engine reports translation on; a real
//! application plays on its own. What goes to the call is a recording sink,
//! or the installed virtual cable (`--to cable`) recorded from its other
//! end; the headphones are always a recording sink. `--metrics-json` writes
//! both directions' measurements for `scripts/e2e-vm-call.ps1`. The command
//! fails if the engine reported an error during the run.
//!
//! ```text
//! anyvox-cli two-way --mic mine.wav --call theirs.wav --sent sent.wav --heard heard.wav --languages fr:en
//! anyvox-cli two-way --mic mine.wav --call theirs.wav --sent sent.wav --heard heard.wav --languages fr:en --scope theirs
//! anyvox-cli two-way --mic mine.wav --call-app <id> --to cable --sent sent.wav --heard heard.wav --languages fr:en --tail-secs 40
//! ```

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use anyvox_audio_win::{VbCableVirtualMic, WasapiAppCatalog, WasapiDeviceCatalog, engine_thread};
use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::connection::ConnectionQuality;
use anyvox_core::api::snapshot::DirectionSnapshot;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::direction::Direction;
use anyvox_core::config::pricing::PriceList;
use anyvox_core::config::settings::Settings;
use anyvox_core::engine::engine::EngineDeps;
use anyvox_core::engine::worker;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::{AppAudioCatalog, AppId};
use anyvox_core::ports::app_volume::NoAppVolume;
use anyvox_core::ports::clock::MonotonicClock;
use anyvox_core::ports::separator::NoSeparation;
use anyvox_core::ports::virtual_mic::VirtualMic;
use anyvox_core::ports::voice_print::NoVoicePrints;
use anyvox_core::ports::volume_restore::NoVolumeRestore;
use anyvox_core::session::policy::Policy;
use anyvox_store::LocalCalendar;
use anyvox_testkit::memory_settings::MemorySettingsStore;
use anyvox_testkit::memory_usage::MemoryUsageStore;
use anyvox_testkit::wav::{read_wav, write_wav};

use crate::app_lookup::{APP_WAIT, wait_for_app};
use crate::app_tee::{Captured, TeeAppCatalog};
use crate::args::{CallInput, Target, TwoWayArgs};
use crate::cable_recorder::CableRecorder;
use crate::catalog::RunVirtualMic;
use crate::cmd::CommandError;
use crate::cmd::run::wait_for_translation;
use crate::console;
use crate::cross_talk::echo_in_capture;
use crate::file_audio::Recording;
use crate::replay_gate::ReplayGate;
use crate::report::Report;
use crate::service::LocalService;
use crate::two_way_catalog::{FILE_CALL, TwoWayCatalog};
use crate::two_way_measure::{CallAudio, Collected, Recorded};
use crate::two_way_metrics::TwoWayMetrics;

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
        ConnectionQuality::Weak(cause) => format!("weak ({})", cause.as_str()),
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

/// What goes to the call: recorded in memory, or played into the virtual
/// cable and recorded from its other end.
enum Sent {
    File(Recording),
    Cable(CableRecorder),
}

impl Sent {
    fn finish(self) -> Result<Recorded, CommandError> {
        Ok(match self {
            Self::File(recording) => recorded(&recording),
            Self::Cable(recorder) => {
                let recording = recorder.finish()?;
                Recorded {
                    samples: recording.samples,
                    timeline: Some(recording.timeline),
                    underrun: None,
                    glitched: Some(recording.glitched_samples),
                }
            }
        })
    }
}

fn recorded(recording: &Recording) -> Recorded {
    Recorded {
        samples: recording.samples(),
        timeline: recording.timeline(),
        underrun: Some(recording.underrun()),
        glitched: None,
    }
}

/// The engine's devices and applications for `args`.
struct Assembly {
    devices: Arc<TwoWayCatalog>,
    apps: Arc<dyn AppAudioCatalog>,
    virtual_mic: Arc<dyn VirtualMic>,
    call_app: AppId,
    sent: Sent,
    captured: Option<Captured>,
}

fn assemble(
    args: &TwoWayArgs,
    mic: &Arc<[f32]>,
    call: &Arc<[f32]>,
    gate: &ReplayGate,
    heard: &Recording,
) -> Result<Assembly, CommandError> {
    let (devices, virtual_mic, sent): (_, Arc<dyn VirtualMic>, _) = match args.target {
        Target::File => {
            let sent = Recording::default();
            let devices = TwoWayCatalog::new(
                Arc::clone(mic),
                Arc::clone(call),
                gate.clone(),
                sent.clone(),
                heard.clone(),
            );
            (devices, Arc::new(RunVirtualMic::File), Sent::File(sent))
        }
        Target::Cable => {
            let system = Arc::new(WasapiDeviceCatalog::new()?);
            let cable = VbCableVirtualMic::new();
            let recording_end = cable
                .capture_device()?
                .ok_or(ErrorCode::VirtualMicMissing)?;
            let recorder = CableRecorder::start(&recording_end)?;
            let devices = TwoWayCatalog::to_devices(
                Arc::clone(mic),
                Arc::clone(call),
                gate.clone(),
                system,
                heard.clone(),
            );
            (
                devices,
                Arc::new(RunVirtualMic::Cable(cable)),
                Sent::Cable(recorder),
            )
        }
    };
    let devices = Arc::new(devices);
    let (apps, call_app, captured): (Arc<dyn AppAudioCatalog>, _, _) = match &args.call {
        CallInput::File(_) => (devices.clone(), AppId::new(FILE_CALL), None),
        CallInput::App(query) => {
            let system: Arc<dyn AppAudioCatalog> = Arc::new(WasapiAppCatalog::new()?);
            let app = wait_for_app(system.as_ref(), query, APP_WAIT)?;
            console::out(format_args!("capturing the call from {}", app.display_name));
            let captured = Captured::default();
            let apps = Arc::new(TeeAppCatalog::new(system, captured.clone()));
            (apps, app.id, Some(captured))
        }
    };
    Ok(Assembly {
        devices,
        apps,
        virtual_mic,
        call_app,
        sent,
        captured,
    })
}

/// Runs the two-way translation of `args.mic` and `args.call`.
pub fn run(args: &TwoWayArgs) -> Result<(), CommandError> {
    let mic = read_input(&args.mic)?;
    let call: Arc<[f32]> = match &args.call {
        CallInput::File(path) => read_input(path)?,
        CallInput::App(_) => Arc::from(Vec::new()),
    };
    let longest = Duration::from_secs_f64(seconds(mic.len().max(call.len())));

    let service = LocalService::start(args.latency)?;
    let gate = ReplayGate::new();
    let heard = Recording::default();
    let Assembly {
        devices,
        apps,
        virtual_mic,
        call_app,
        sent,
        captured,
    } = assemble(args, &mic, &call, &gate, &heard)?;
    let settings = Settings {
        languages: Some(args.languages.clone()),
        call_app: Some(call_app),
        call_scope: args.scope,
        ..Settings::default()
    };
    let deps = EngineDeps {
        clock: Arc::new(MonotonicClock::new()),
        connector: service.connector(),
        devices,
        apps,
        virtual_mic,
        keys: service.key_vault(),
        active_key: service.active_key(),
        settings: Arc::new(MemorySettingsStore::with(settings)),
        app_volume: Arc::new(NoAppVolume),
        volume_restore: Arc::new(NoVolumeRestore),
        usage: Arc::new(MemoryUsageStore::new()),
        calendar: Arc::new(LocalCalendar),
        pricing: PriceList::default(),
        separation: Arc::new(NoSeparation),
        voice_prints: Arc::new(NoVoicePrints),
        people_voices: Default::default(),
    };

    let (handle, events, worker) = worker::spawn_prepared(deps, Policy::default(), engine_thread)?;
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
    let sent = sent.finish()?;
    let heard = recorded(&heard);
    write_wav(&args.sent, INTERNAL_SAMPLE_RATE, &sent.samples)?;
    write_wav(&args.heard, INTERNAL_SAMPLE_RATE, &heard.samples)?;

    let connections = service.connections();
    let call_seconds = captured.as_ref().map_or(seconds(call.len()), |captured| {
        seconds(captured.samples().len())
    });
    console::out(format_args!(
        "microphone {:.2} s, call {:.2} s, sessions {}",
        seconds(mic.len()),
        call_seconds,
        connections.len()
    ));
    print_direction("to the call", sent.samples.len(), &snapshot.outbound);
    print_direction("to the user", heard.samples.len(), &snapshot.inbound);
    let codes = report.error_codes();
    if !codes.is_empty() {
        console::out(format_args!("errors: {}", codes.join(", ")));
    }
    if let Some(path) = &args.metrics_json {
        let captured_call = captured.as_ref().map(|captured| Recorded {
            samples: captured.samples(),
            timeline: captured.timeline(),
            underrun: None,
            glitched: Some(captured.glitched()),
        });
        let collected = Collected {
            mic: &mic,
            call: match &captured_call {
                Some(recorded) => CallAudio::App(recorded),
                None => CallAudio::File(&call),
            },
            sent: &sent,
            heard: &heard,
            origin: gate.started_at(),
        };
        let measured = collected.measure();
        // A file call cannot hold our translation: nothing to measure.
        let echo = match args.call {
            CallInput::File(_) => None,
            CallInput::App(_) => Some(echo_in_capture(
                &measured.call_spans,
                &measured.outbound.own.sentences,
            )),
        };
        let metrics = TwoWayMetrics {
            target: match args.target {
                Target::File => "file",
                Target::Cable => "cable",
            },
            call_source: match args.call {
                CallInput::File(_) => "file",
                CallInput::App(_) => "app",
            },
            injected_latency: args.latency,
            sessions: connections.len(),
            audio_messages: connections.iter().map(|c| c.audio_messages).sum(),
            errors: codes.clone(),
            echo_in_capture: echo,
            capture_opened: captured.as_ref().map(Captured::opened),
            outbound: collected.outbound(
                measured.outbound,
                report.latencies_of(Direction::Outbound),
                &snapshot.outbound,
            ),
            inbound: collected.inbound(
                measured.inbound,
                report.latencies_of(Direction::Inbound),
                &snapshot.inbound,
            ),
        };
        metrics.write(path)?;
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
    use anyvox_core::api::connection::{UnavailableCause, WeakCause};

    use super::*;

    #[test]
    fn qualities_are_codes() {
        assert_eq!(quality(ConnectionQuality::Normal), "normal");
        assert_eq!(
            quality(ConnectionQuality::Weak(WeakCause::Slow)),
            "weak (slow)"
        );
        assert_eq!(
            quality(ConnectionQuality::Unavailable(UnavailableCause::Quota)),
            "unavailable (quota)"
        );
    }
}
