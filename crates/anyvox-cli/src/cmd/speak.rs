//! `speak`: the "speak" mode through the full engine, translated by the
//! local fake server (never the real service).
//!
//! The voice is a WAV file played as the microphone (`--input`) or the real
//! microphone (until Enter, or `--secs`). The translation goes to the
//! virtual cable, to a playback device, or to memory (`file:<path.wav>`):
//! once translation stops, the recording is saved as that WAV file, or as a
//! numbered name beside it when it exists. The command fails if the engine
//! reported an error. Neither audio nor translated text is ever printed.
//!
//! ```text
//! anyvox-cli speak --input speech.wav --languages fr:en --to file:out.wav
//! anyvox-cli speak --languages fr:en --to cable --secs 60
//! ```

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use anyvox_audio_win::{VbCableVirtualMic, WasapiDeviceCatalog, engine_thread};
use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::recording::RecordingState;
use anyvox_core::api::reply::Reply;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::mode::Mode;
use anyvox_core::config::pricing::PriceList;
use anyvox_core::config::settings::Settings;
use anyvox_core::config::speak::SpeakOutput;
use anyvox_core::engine::engine::EngineDeps;
use anyvox_core::engine::handle::EngineHandle;
use anyvox_core::engine::worker;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::NoAppAudio;
use anyvox_core::ports::app_volume::NoAppVolume;
use anyvox_core::ports::clock::MonotonicClock;
use anyvox_core::ports::devices::{DeviceCatalog, DeviceId};
use anyvox_core::ports::separator::NoSeparation;
use anyvox_core::ports::virtual_mic::{VirtualMic, VirtualMicStatus};
use anyvox_core::ports::voice_print::NoVoicePrints;
use anyvox_core::ports::volume_restore::NoVolumeRestore;
use anyvox_core::session::policy::Policy;
use anyvox_store::LocalCalendar;
use anyvox_testkit::memory_settings::MemorySettingsStore;
use anyvox_testkit::memory_usage::MemoryUsageStore;
use anyvox_testkit::wav::read_wav;

use crate::args::{SpeakArgs, SpeakTarget};
use crate::catalog::{RunCatalog, RunVirtualMic};
use crate::cmd::CommandError;
use crate::cmd::run::wait_for_translation;
use crate::console;
use crate::file_audio::Recording;
use crate::replay_gate::ReplayGate;
use crate::report::Report;
use crate::service::LocalService;
use crate::speak_save::save;
use crate::speak_stop::enter_pressed;

/// Longest wait for the engine to confirm translation is off.
const SWITCH_OFF_TIMEOUT: Duration = Duration::from_secs(5);
/// Granularity of the wait for a stop request.
const POLL: Duration = Duration::from_millis(100);

/// Reads the input file as mono 48 kHz samples.
fn read_input(path: &std::path::Path) -> Result<Arc<[f32]>, CommandError> {
    let wav = read_wav(path)?;
    if wav.sample_rate != INTERNAL_SAMPLE_RATE {
        return Err(format!(
            "the input must be sampled at {INTERNAL_SAMPLE_RATE} Hz (found {} Hz)",
            wav.sample_rate
        )
        .into());
    }
    Ok(wav.samples.into())
}

/// What the engine uses as devices.
struct Devices {
    catalog: Arc<dyn DeviceCatalog>,
    virtual_mic: Arc<dyn VirtualMic>,
}

/// Where the engine's microphone and playback come from.
fn devices(
    args: &SpeakArgs,
    input: Option<Arc<[f32]>>,
    gate: &ReplayGate,
) -> Result<Devices, CommandError> {
    let to_file = matches!(args.target, SpeakTarget::File(_));
    match (input, to_file) {
        // The memory target needs no playback device: no device at all.
        (Some(input), true) => Ok(Devices {
            catalog: Arc::new(RunCatalog::to_file(
                input,
                gate.clone(),
                Recording::default(),
            )),
            virtual_mic: Arc::new(RunVirtualMic::File),
        }),
        (Some(input), false) => Ok(Devices {
            catalog: Arc::new(RunCatalog::to_devices(
                input,
                gate.clone(),
                Arc::new(WasapiDeviceCatalog::new()?),
            )),
            virtual_mic: Arc::new(VbCableVirtualMic::new()),
        }),
        (None, _) => Ok(Devices {
            catalog: Arc::new(WasapiDeviceCatalog::new()?),
            virtual_mic: Arc::new(VbCableVirtualMic::new()),
        }),
    }
}

/// The engine's output for the chosen target.
fn speak_output(
    target: &SpeakTarget,
    virtual_mic: &dyn VirtualMic,
) -> Result<SpeakOutput, CommandError> {
    match target {
        SpeakTarget::File(_) => Ok(SpeakOutput::File),
        SpeakTarget::Device(id) => Ok(SpeakOutput::Device(Some(DeviceId::new(id.as_str())))),
        SpeakTarget::Cable => match virtual_mic.status()? {
            VirtualMicStatus::Ready { render_device, .. } => {
                Ok(SpeakOutput::Device(Some(render_device)))
            }
            _ => Err(ErrorCode::VirtualMicMissing.into()),
        },
    }
}

/// Records events until `stop` says so, or `deadline` passes.
fn run_until(
    events: &Receiver<EngineEvent>,
    report: &mut Report,
    deadline: Option<Instant>,
    stop: Option<&Receiver<()>>,
) -> Result<(), CommandError> {
    loop {
        let wait = match deadline {
            Some(deadline) => match deadline.checked_duration_since(Instant::now()) {
                Some(left) => left.min(POLL),
                None => return Ok(()),
            },
            None => POLL,
        };
        match events.recv_timeout(wait) {
            Ok(event) => report.record(&event),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err("the engine stopped".into()),
        }
        if let Some(stop) = stop
            && !matches!(stop.try_recv(), Err(TryRecvError::Empty))
        {
            return Ok(());
        }
    }
}

/// Switches translation off and waits for the engine to confirm it.
fn switch_off(
    handle: &EngineHandle,
    events: &Receiver<EngineEvent>,
    report: &mut Report,
) -> Result<(), CommandError> {
    handle.send(EngineCommand::SetTranslationEnabled(false));
    let deadline = Instant::now() + SWITCH_OFF_TIMEOUT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match events.recv_timeout(left) {
            Ok(EngineEvent::TranslationEnabledChanged(false)) => return Ok(()),
            Ok(event) => report.record(&event),
            Err(RecvTimeoutError::Timeout) => return Err("translation did not switch off".into()),
            Err(RecvTimeoutError::Disconnected) => return Err("the engine stopped".into()),
        }
    }
}

/// Saves the recording the engine kept to `path`; returns its duration.
fn save_recording(handle: &EngineHandle, path: &std::path::Path) -> Result<Duration, CommandError> {
    if handle.snapshot().recording.state != RecordingState::Ready {
        return Err(ErrorCode::RecordingUnavailable.into());
    }
    let (reply, answer) = Reply::channel();
    handle.send(EngineCommand::TakeRecording(reply));
    let recorded = answer.recv().map_err(|_| "the engine stopped")??;
    let written = save(&recorded, path)?;
    // The file name only: the folder may hold the user's name.
    console::out(format_args!(
        "recording saved as {}",
        written
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    ));
    Ok(recorded.duration())
}

/// Runs the "speak" mode as `args` ask.
pub fn run(args: &SpeakArgs) -> Result<(), CommandError> {
    let input = args.input.as_deref().map(read_input).transpose()?;
    let input_duration = input.as_ref().map_or(Duration::ZERO, |samples| {
        Duration::from_secs_f64(samples.len() as f64 / f64::from(INTERNAL_SAMPLE_RATE))
    });

    let service = LocalService::start(args.latency)?;
    let gate = ReplayGate::new();
    let Devices {
        catalog,
        virtual_mic,
    } = devices(args, input, &gate)?;
    let settings = Settings {
        languages: Some(args.languages.clone()),
        speak_output: speak_output(&args.target, virtual_mic.as_ref())?,
        speak_playback: args.playback,
        speak_echo_guard: args.echo_guard,
        ..Settings::default()
    };
    let deps = EngineDeps {
        clock: Arc::new(MonotonicClock::new()),
        connector: service.connector(),
        devices: catalog,
        apps: Arc::new(NoAppAudio),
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
    handle.send(EngineCommand::SetMode(Mode::Speak));
    handle.send(EngineCommand::SetTranslationEnabled(true));
    let mut report = Report::default();
    wait_for_translation(&events, &mut report)?;
    gate.open();
    if args.input.is_some() {
        let deadline = Instant::now() + input_duration + args.tail;
        run_until(&events, &mut report, Some(deadline), None)?;
    } else if let Some(secs) = args.secs {
        run_until(&events, &mut report, Some(Instant::now() + secs), None)?;
    } else {
        console::out(format_args!("translating: press Enter to stop"));
        run_until(&events, &mut report, None, Some(&enter_pressed()))?;
    }
    switch_off(&handle, &events, &mut report)?;
    let saved = match &args.target {
        SpeakTarget::File(path) => Some(save_recording(&handle, path)?),
        _ => None,
    };
    // Shuts the engine down (sessions closed) before reading the server.
    drop(worker);

    let connections = service.connections();
    let audio_messages: usize = connections.iter().map(|c| c.audio_messages).sum();
    let stream_ends: usize = connections.iter().map(|c| c.stream_ends).sum();
    console::out(format_args!(
        "input {:.2} s, recording {:.2} s",
        input_duration.as_secs_f64(),
        saved.map_or(0.0, |duration| duration.as_secs_f64())
    ));
    console::out(format_args!(
        "sessions {}, audio messages {audio_messages}, stream ends {stream_ends}",
        connections.len()
    ));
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
