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
//!
//! After the input ends the run lasts at least `--tail-secs`, then until the
//! engine is at rest (no active session, playback buffer empty), at most
//! `--max-tail-secs`, so the end of the translation is not cut by the bench.
//!
//! With `--metrics-json` it also writes, per sentence of the input, when the
//! translated sound was heard against when it was spoken (both on the wall
//! clock), plus sessions and error codes, for `scripts/e2e-vm.ps1`.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use anyvox_audio_win::{VbCableVirtualMic, WasapiDeviceCatalog, engine_thread};
use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::snapshot::DirectionSnapshot;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::pricing::PriceList;
use anyvox_core::config::settings::Settings;
use anyvox_core::engine::engine::EngineDeps;
use anyvox_core::engine::worker;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::NoAppAudio;
use anyvox_core::ports::app_volume::NoAppVolume;
use anyvox_core::ports::clock::MonotonicClock;
use anyvox_core::ports::devices::DeviceCatalog;
use anyvox_core::ports::virtual_mic::VirtualMic;
use anyvox_core::ports::volume_restore::NoVolumeRestore;
use anyvox_core::session::policy::Policy;
use anyvox_core::session::state::SessionState;
use anyvox_fake_gemini::ConnectionRecord;
use anyvox_store::LocalCalendar;
use anyvox_testkit::memory_settings::MemorySettingsStore;
use anyvox_testkit::memory_usage::MemoryUsageStore;
use anyvox_testkit::wav::{read_wav, write_wav};

use crate::analysis;
use crate::args::{RunArgs, Target};
use crate::backlog_probe::{BacklogProbe, BacklogSample};
use crate::cable_recorder::CableRecorder;
use crate::catalog::{RunCatalog, RunVirtualMic};
use crate::cmd::CommandError;
use crate::console;
use crate::file_audio::Recording;
use crate::metrics_json::RunMetrics;
use crate::replay_gate::ReplayGate;
use crate::report::Report;
use crate::run_service::RunService;
use crate::sentences::Pairing;
use crate::timeline::{Timeline, samples_to_seconds, signed_seconds};

/// Longest wait for the engine to report translation on.
const SWITCH_ON_TIMEOUT: Duration = Duration::from_secs(5);

/// Interval between two checks that the engine is at rest.
const REST_POLL: Duration = Duration::from_millis(250);

/// Consecutive checks at rest needed to end the run.
const AT_REST_POLLS: u32 = 2;

/// Whether the direction has finished: no active session (stream ended, or
/// nothing ever opened) and no translated audio waiting to be played.
fn is_at_rest(outbound: &DirectionSnapshot) -> bool {
    matches!(
        outbound.state,
        SessionState::Idle | SessionState::Dormant | SessionState::Off | SessionState::Blocked(_)
    ) && outbound.playback_backlog.is_zero()
}

/// Records events until `deadline`.
fn record_until(
    events: &Receiver<EngineEvent>,
    report: &mut Report,
    deadline: Instant,
) -> Result<(), CommandError> {
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left) {
            Ok(event) => report.record(&event),
            Err(RecvTimeoutError::Timeout) => break,
            Err(RecvTimeoutError::Disconnected) => return Err("the engine stopped".into()),
        }
    }
    Ok(())
}

/// Where the heard audio is collected.
enum Heard {
    File(Recording),
    Cable(CableRecorder),
}

/// What was heard once the run is over.
struct HeardAudio {
    samples: Vec<f32>,
    /// Samples the recording sink had to play as silence (file target only).
    underrun: Option<u64>,
    /// Samples the cable capture lost (cable target only).
    capture_glitched: Option<u64>,
    /// When each sample was heard; `None` if nothing was ever played.
    timeline: Option<Timeline>,
}

impl Heard {
    fn finish(self) -> Result<HeardAudio, CommandError> {
        match self {
            Self::File(recording) => Ok(HeardAudio {
                samples: recording.samples(),
                underrun: Some(recording.underrun()),
                capture_glitched: None,
                timeline: recording.timeline(),
            }),
            Self::Cable(recorder) => {
                let recording = recorder.finish()?;
                Ok(HeardAudio {
                    samples: recording.samples,
                    underrun: None,
                    capture_glitched: Some(recording.glitched_samples),
                    timeline: Some(recording.timeline),
                })
            }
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
    let input_for_metrics = Arc::clone(&input);
    let input_duration =
        Duration::from_secs_f64(input_samples as f64 / f64::from(INTERNAL_SAMPLE_RATE));

    let service = RunService::start(args)?;
    let gate = ReplayGate::new();
    let RunDevices {
        catalog,
        virtual_mic,
        heard,
    } = devices(input, gate.clone(), args.target)?;
    let settings = Settings {
        languages: Some(args.languages.clone()),
        call_scope: CallScope::Both,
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
    };

    let mut policy = Policy::default();
    if let Some(factor) = args.burst_factor {
        policy.burst_factor = factor;
    }
    let (handle, events, worker) = worker::spawn_prepared(deps, policy, engine_thread)?;
    handle.send(EngineCommand::SetTranslationEnabled(true));
    let mut report = Report::default();
    wait_for_translation(&events, &mut report)?;
    gate.open();
    let probe = BacklogProbe::start(handle.clone());
    let started = Instant::now();
    record_until(&events, &mut report, started + input_duration + args.tail)?;
    // Past the least tail, wait for the engine to finish (not a fixed time:
    // the product's tail stretches while the translation has sound).
    let limit = started + input_duration + args.max_tail.max(args.tail);
    let mut at_rest = 0;
    while Instant::now() < limit && at_rest < AT_REST_POLLS {
        record_until(&events, &mut report, Instant::now() + REST_POLL)?;
        if is_at_rest(&handle.snapshot().outbound) {
            at_rest += 1;
        } else {
            at_rest = 0;
        }
    }
    if at_rest < AT_REST_POLLS {
        console::err(format_args!(
            "warning: the engine was still busy {} s after the input ended; stopped there",
            args.max_tail.max(args.tail).as_secs()
        ));
    }
    let outbound = handle.snapshot().outbound;
    let probe_start = probe.start;
    let backlog = probe.finish();
    // Shuts the engine down (sessions closed) before collecting the output.
    drop(worker);
    let heard = heard.finish()?;
    write_wav(&args.output, INTERNAL_SAMPLE_RATE, &heard.samples)?;

    let connections = service.connections();
    report.print(
        input_samples,
        heard.samples.len(),
        heard.underrun,
        &outbound,
        &connections,
    );
    if let Some(path) = &args.metrics_json {
        let measured = Measured {
            input: &input_for_metrics,
            heard: &heard,
            origin: gate.started_at(),
            report: &report,
            outbound: &outbound,
            connections: &connections,
            backlog: &backlog,
            probe_start,
        };
        measured.metrics(args).write(path)?;
    }
    if service.counts_connections() && connections.is_empty() {
        return Err("no session reached the local server".into());
    }
    if report.has_errors() {
        return Err("the engine reported errors during the run".into());
    }
    Ok(())
}

/// What a finished run gathered, turned into [`RunMetrics`].
struct Measured<'a> {
    input: &'a [f32],
    heard: &'a HeardAudio,
    /// Capture instant of the file's first sample, if the replay began.
    origin: Option<Instant>,
    report: &'a Report,
    outbound: &'a DirectionSnapshot,
    connections: &'a [ConnectionRecord],
    /// Playback backlog sampled during the run.
    backlog: &'a [BacklogSample],
    /// Instant the backlog samples are counted from.
    probe_start: Instant,
}

impl Measured<'_> {
    fn metrics(&self, args: &RunArgs) -> RunMetrics {
        let pairing = match (&self.heard.timeline, self.origin) {
            (Some(timeline), Some(origin)) => {
                analysis::measure(self.input, &self.heard.samples, timeline, origin)
            }
            _ => Pairing {
                sentences: Vec::new(),
                stray: 0,
            },
        };
        RunMetrics {
            target: match args.target {
                Target::File => "file",
                Target::Cable => "cable",
            },
            injected_latency: args.latency,
            injected_jitter: args.jitter,
            real_service: args.free_key,
            input_seconds: samples_to_seconds(self.input.len()),
            output_seconds: samples_to_seconds(self.heard.samples.len()),
            sessions: self.connections.len(),
            audio_messages: self.connections.iter().map(|c| c.audio_messages).sum(),
            stream_ends: self.connections.iter().map(|c| c.stream_ends).sum(),
            engine_latencies: self.report.latencies().to_vec(),
            errors: self.report.error_codes(),
            dropped_translation: self.outbound.dropped_translation,
            dropped_outgoing: self.outbound.dropped_outgoing,
            send_errors: self.outbound.send_errors,
            playback: self.outbound.playback,
            underrun_samples: self.heard.underrun,
            capture_glitched_samples: self.heard.capture_glitched,
            pairing,
            backlog_trace: self.backlog_trace(),
        }
    }

    /// The backlog samples, in seconds from the file's first sample (from
    /// the probe's start if the replay never began).
    fn backlog_trace(&self) -> Vec<(f64, Duration)> {
        let shift = self
            .origin
            .map_or(0.0, |origin| signed_seconds(origin, self.probe_start));
        self.backlog
            .iter()
            .map(|sample| (sample.at + shift, sample.backlog))
            .collect()
    }
}

/// Records events until the engine reports translation on.
pub(super) fn wait_for_translation(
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
