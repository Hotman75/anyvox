//! `run`: plays a WAV file as the microphone through the full outbound
//! engine, translated by the local fake server, and saves what the call
//! would hear.
//!
//! The input file starts playing once the engine reports translation on
//! (silence before), so its first words are translated. The command fails if
//! the engine reported an error during the run.
//!
//! With `--to file` the engine writes into a recording sink standing in for
//! the virtual cable (no device needed). With `--to cable` it plays into the
//! installed virtual cable and the cable's recording end is captured, which
//! checks the real device path end to end:
//!
//! ```text
//! anyvox-cli run --input speech.wav --output heard.wav --languages fr:en --to cable
//! ```

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use anyvox_audio_win::{VbCableVirtualMic, WasapiDeviceCatalog};
use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::settings::Settings;
use anyvox_core::engine::engine::EngineDeps;
use anyvox_core::engine::worker;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::clock::MonotonicClock;
use anyvox_core::ports::devices::DeviceCatalog;
use anyvox_core::ports::virtual_mic::VirtualMic;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::memory_settings::MemorySettingsStore;
use anyvox_testkit::wav::{read_wav, write_wav};

use crate::args::{RunArgs, Target};
use crate::cable_recorder::CableRecorder;
use crate::catalog::{RunCatalog, RunVirtualMic};
use crate::cmd::CommandError;
use crate::file_audio::Recording;
use crate::replay_gate::ReplayGate;
use crate::report::Report;
use crate::service::LocalService;

/// Longest wait for the engine to report translation on.
const SWITCH_ON_TIMEOUT: Duration = Duration::from_secs(5);

/// Where the heard audio is collected.
enum Heard {
    File(Recording),
    Cable(CableRecorder),
}

impl Heard {
    /// Samples heard, and how many the recording sink had to play as
    /// silence (file target only).
    fn finish(self) -> Result<(Vec<f32>, Option<u64>), CommandError> {
        match self {
            Self::File(recording) => Ok((recording.samples(), Some(recording.underrun()))),
            Self::Cable(recorder) => Ok((recorder.finish()?, None)),
        }
    }
}

/// Devices for the chosen target, and where to collect what is heard.
struct RunDevices {
    catalog: Arc<dyn DeviceCatalog>,
    virtual_mic: Arc<dyn VirtualMic>,
    heard: Heard,
}

fn devices(
    input: Arc<[f32]>,
    gate: ReplayGate,
    target: Target,
) -> Result<RunDevices, CommandError> {
    match target {
        Target::File => {
            let recording = Recording::default();
            Ok(RunDevices {
                catalog: Arc::new(RunCatalog::to_file(input, gate, recording.clone())),
                virtual_mic: Arc::new(RunVirtualMic::File),
                heard: Heard::File(recording),
            })
        }
        Target::Cable => {
            let system = Arc::new(WasapiDeviceCatalog::new()?);
            let cable = VbCableVirtualMic::new();
            let recording_end = cable
                .capture_device()?
                .ok_or(ErrorCode::VirtualMicMissing)?;
            let recorder = CableRecorder::start(&recording_end)?;
            Ok(RunDevices {
                catalog: Arc::new(RunCatalog::to_devices(input, gate, system)),
                virtual_mic: Arc::new(RunVirtualMic::Cable(cable)),
                heard: Heard::Cable(recorder),
            })
        }
    }
}

/// Runs the translation of `args.input` and writes `args.output`.
pub fn run(args: &RunArgs) -> Result<(), CommandError> {
    let wav = read_wav(&args.input)?;
    if wav.sample_rate != INTERNAL_SAMPLE_RATE {
        return Err(format!(
            "the input must be sampled at {INTERNAL_SAMPLE_RATE} Hz (found {} Hz)",
            wav.sample_rate
        )
        .into());
    }
    let input_samples = wav.samples.len();
    let input: Arc<[f32]> = wav.samples.into();
    let input_duration =
        Duration::from_secs_f64(input_samples as f64 / f64::from(INTERNAL_SAMPLE_RATE));

    let service = LocalService::start(args.latency)?;
    let gate = ReplayGate::new();
    let RunDevices {
        catalog,
        virtual_mic,
        heard,
    } = devices(input, gate.clone(), args.target)?;
    let settings = Settings {
        languages: Some(args.languages.clone()),
        ..Settings::default()
    };
    let deps = EngineDeps {
        clock: Arc::new(MonotonicClock::new()),
        connector: service.connector(),
        devices: catalog,
        virtual_mic,
        secrets: service.secrets(),
        settings: Arc::new(MemorySettingsStore::with(settings)),
    };

    let (handle, events, worker) = worker::spawn(deps, Policy::default())?;
    handle.send(EngineCommand::SetTranslationEnabled(true));
    let mut report = Report::default();
    wait_for_translation(&events, &mut report)?;
    gate.open();
    let deadline = Instant::now() + input_duration + args.tail;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left) {
            Ok(event) => report.record(&event),
            Err(RecvTimeoutError::Timeout) => break,
            Err(RecvTimeoutError::Disconnected) => return Err("the engine stopped".into()),
        }
    }
    let outbound = handle.snapshot().outbound;
    // Shuts the engine down (sessions closed) before collecting the output.
    drop(worker);
    let (heard, underrun) = heard.finish()?;
    write_wav(&args.output, INTERNAL_SAMPLE_RATE, &heard)?;

    let connections = service.connections();
    report.print(
        input_samples,
        heard.len(),
        underrun,
        &outbound,
        &connections,
    );
    if connections.is_empty() {
        return Err("no session reached the local server".into());
    }
    if report.has_errors() {
        return Err("the engine reported errors during the run".into());
    }
    Ok(())
}

/// Records events until the engine reports translation on.
fn wait_for_translation(
    events: &Receiver<EngineEvent>,
    report: &mut Report,
) -> Result<(), CommandError> {
    let deadline = Instant::now() + SWITCH_ON_TIMEOUT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match events.recv_timeout(left) {
            Ok(EngineEvent::TranslationEnabledChanged(true)) => return Ok(()),
            Ok(event) => report.record(&event),
            Err(RecvTimeoutError::Timeout) => return Err("translation did not switch on".into()),
            Err(RecvTimeoutError::Disconnected) => return Err("the engine stopped".into()),
        }
    }
}
