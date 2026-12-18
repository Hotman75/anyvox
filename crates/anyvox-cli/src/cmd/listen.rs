//! `listen`: translates a real application playing sound in the "listen"
//! mode, assembled like the app (the system's application capture and
//! mixer, a restore journal), through the local fake server (the real
//! service with the free key with `--free-key`). What the user
//! hears (the headphones) is a recording sink; nothing goes to the cable.
//!
//! Meanwhile a second access to the mixer reads the application's level:
//! `--metrics-json` tells whether it was lowered only while the translation
//! played, to the asked depth, and set back to its own level once
//! translation is off and once the engine quit. The command fails if the
//! engine reported an error or the level was not set back.
//!
//! With `--journal`, the volume journal is the app's file in that folder:
//! levels a killed run left there are set back before the own level is
//! read, so a lowered level is never taken for the application's own.
//!
//! ```text
//! anyvox-cli listen --app <id> --heard heard.wav --languages fr:en --secs 30
//! ```

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use anyvox_audio_win::{WasapiAppCatalog, WasapiAppVolume, engine_thread};
use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::direction::Direction;
use anyvox_core::config::mode::Mode;
use anyvox_core::config::original_volume::original_depth;
use anyvox_core::config::pricing::PriceList;
use anyvox_core::config::settings::Settings;
use anyvox_core::config::volume::Volume;
use anyvox_core::engine::engine::EngineDeps;
use anyvox_core::engine::worker;
use anyvox_core::ports::app_audio::AppAudioCatalog;
use anyvox_core::ports::app_volume::AppVolume;
use anyvox_core::ports::clock::MonotonicClock;
use anyvox_core::ports::separator::NoSeparation;
use anyvox_core::ports::voice_print::NoVoicePrints;
use anyvox_core::session::policy::Policy;
use anyvox_store::LocalCalendar;
use anyvox_testkit::memory_settings::MemorySettingsStore;
use anyvox_testkit::memory_usage::MemoryUsageStore;
use anyvox_testkit::wav::{read_wav, write_wav};

use crate::app_lookup::{APP_WAIT, wait_for_app};
use crate::app_tee::{Captured, TeeAppCatalog};
use crate::args::ListenArgs;
use crate::catalog::RunVirtualMic;
use crate::cmd::CommandError;
use crate::cmd::run::wait_for_translation;
use crate::console;
use crate::file_audio::Recording;
use crate::level_probe::{LevelProbe, LevelSample, read_level};
use crate::listen_levels::{Reading, analyse};
use crate::listen_loudness::{overall_db, per_sentence, segments};
use crate::listen_metrics::ListenMetrics;
use crate::replay_gate::ReplayGate;
use crate::report::Report;
use crate::run_service::RunService;
use crate::timeline::{samples_to_seconds, signed_seconds};
use crate::two_way_catalog::TwoWayCatalog;
use crate::volume_journal::{VolumeJournal, recover};

/// Longest wait for translation to switch off.
const SWITCH_OFF_TIMEOUT: Duration = Duration::from_secs(5);
/// Wait after switching off before reading the level back.
const SETTLE: Duration = Duration::from_millis(500);
/// Wait between two looks at the events and the level.
const LOOK_STEP: Duration = Duration::from_millis(50);
/// With `--stop-while-lowered`, the level must be this close to the asked
/// depth (share of its own level) before stopping.
const STOP_MARGIN: f32 = 0.05;
/// With `--stop-while-lowered`, listening lasts at least this long, so a
/// translated sentence is heard before stopping.
const STOP_NOT_BEFORE: Duration = Duration::from_secs(3);
/// A level set back within this of the own level counts as restored.
const RESTORED_MARGIN: f32 = 0.02;

/// Runs the "listen" mode on `args.app`.
pub fn run(args: &ListenArgs) -> Result<(), CommandError> {
    let system: Arc<dyn AppAudioCatalog> = Arc::new(WasapiAppCatalog::new()?);
    let app = wait_for_app(system.as_ref(), &args.app, APP_WAIT)?;
    let probe_volume: Arc<dyn AppVolume> = Arc::new(WasapiAppVolume::new()?);
    let journal = VolumeJournal::open(args.journal.as_deref());
    let recovered = recover(probe_volume.as_ref(), &journal)?;
    if recovered.restored > 0 || recovered.left > 0 {
        console::out(format_args!(
            "journal: {} level(s) set back, {} left",
            recovered.restored, recovered.left
        ));
    }
    let own_level = read_level(probe_volume.as_ref(), &app.id);
    let Some(own) = own_level else {
        return Err("the application's level cannot be read".into());
    };
    console::out(format_args!(
        "listening to {} (own level {own:.2})",
        app.display_name
    ));

    let service = RunService::start_plain(args.free_key, args.latency)?;
    let heard = Recording::default();
    let captured = Captured::default();
    let devices = Arc::new(TwoWayCatalog::new(
        Arc::from(Vec::new()),
        Arc::from(Vec::new()),
        ReplayGate::new(),
        Recording::default(),
        heard.clone(),
    ));
    let mut settings = Settings {
        languages: Some(args.languages.clone()),
        listen_app: Some(app.id.clone()),
        ..Settings::default()
    };
    if let Some(percent) = args.listen_volume {
        settings.original_volume = Volume::from_percent(percent);
    }
    let depth = original_depth(settings.original_volume);
    let deps = EngineDeps {
        clock: Arc::new(MonotonicClock::new()),
        connector: service.connector(),
        devices,
        apps: Arc::new(TeeAppCatalog::new(system, captured.clone())),
        virtual_mic: Arc::new(RunVirtualMic::File),
        keys: service.key_vault(),
        active_key: service.active_key(),
        settings: Arc::new(MemorySettingsStore::with(settings)),
        app_volume: Arc::new(WasapiAppVolume::new()?),
        volume_restore: journal.store(),
        usage: Arc::new(MemoryUsageStore::new()),
        calendar: Arc::new(LocalCalendar),
        pricing: PriceList::default(),
        separation: Arc::new(NoSeparation),
        voice_prints: Arc::new(NoVoicePrints),
        people_voices: Default::default(),
    };

    let probe = LevelProbe::start(Arc::clone(&probe_volume), app.id.clone());
    let (handle, events, worker) = worker::spawn_prepared(deps, Policy::default(), engine_thread)?;
    handle.send(EngineCommand::SetMode(Mode::Listen));
    handle.send(EngineCommand::SetTranslationEnabled(true));
    let mut report = Report::default();
    wait_for_translation(&events, &mut report)?;
    let origin = Instant::now();

    let deadline = origin + args.length;
    let mut stopped_while_lowered = false;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left.min(LOOK_STEP)) {
            Ok(event) => report.record(&event),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err("the engine stopped".into()),
        }
        if args.stop_while_lowered
            && origin.elapsed() >= STOP_NOT_BEFORE
            && at_depth(probe.latest(), own, depth)
        {
            stopped_while_lowered = true;
            break;
        }
    }
    let stop = Instant::now();
    handle.send(EngineCommand::SetTranslationEnabled(false));
    wait_for_switch_off(&events, &mut report)?;
    thread::sleep(SETTLE);
    let level_after_stop = read_level(probe_volume.as_ref(), &app.id);
    let playback = handle.snapshot().inbound.playback;
    // Quits the engine (sessions closed, levels set back) before reading
    // the outputs.
    drop(handle);
    drop(worker);
    for event in events.try_iter() {
        report.record(&event);
    }
    let level_after_quit = read_level(probe_volume.as_ref(), &app.id);
    let journal_after = journal.entries()?;
    let readings = probe.finish();

    let heard_samples = heard.samples();
    write_wav(&args.heard, INTERNAL_SAMPLE_RATE, &heard_samples)?;
    // The real service counts no connections: its session count is unknown.
    let sessions = service
        .counts_connections()
        .then(|| service.connections().len());
    console::out(format_args!(
        "heard {:.2} s, sessions {}, level after stop {}, after quit {}, journal {}",
        samples_to_seconds(heard_samples.len()),
        sessions.map_or_else(|| "n/a".to_owned(), |count| count.to_string()),
        shown(level_after_stop),
        shown(level_after_quit),
        journal_after
    ));
    let codes = report.error_codes();
    if !codes.is_empty() {
        console::out(format_args!("errors: {}", codes.join(", ")));
    }

    if let Some(path) = &args.metrics_json {
        let stop_at = signed_seconds(origin, stop);
        let heard_segments = heard
            .timeline()
            .map(|timeline| segments(&heard_samples, |index| timeline.seconds_from(origin, index)))
            .unwrap_or_default();
        let captured_samples = captured.samples();
        let captured_segments = captured
            .timeline()
            .map(|timeline| {
                segments(&captured_samples, |index| {
                    timeline.seconds_from(origin, index)
                })
            })
            .unwrap_or_default();
        let heard_spans: Vec<_> = heard_segments.iter().map(|s| s.span).collect();
        let reference_db = match &args.reference {
            Some(path) => {
                let wav = read_wav(path)?;
                overall_db(&segments(&wav.samples, samples_to_seconds))
            }
            None => None,
        };
        let metrics = ListenMetrics {
            injected_latency: args.latency,
            depth,
            stopped_while_lowered,
            stop_at,
            own_level,
            level_after_stop,
            level_after_quit,
            journal_after,
            journal_recovered: recovered.restored,
            levels: analyse(
                &relative(&readings, origin),
                own,
                depth,
                &heard_spans,
                stop_at,
            ),
            sessions,
            errors: codes.clone(),
            engine_latencies: report.latencies_of(Direction::Inbound),
            capture_opened: captured.opened(),
            capture_glitched_samples: captured.glitched(),
            underrun_samples: heard.underrun(),
            playback,
            reference_db,
            sentences: per_sentence(&captured_segments, &heard_segments),
        };
        metrics.write(path)?;
    }

    if sessions == Some(0) {
        return Err("no session reached the local server".into());
    }
    if report.has_errors() {
        return Err("the engine reported errors during the run".into());
    }
    if !restored(level_after_quit, own) {
        return Err("the application was not set back to its own level".into());
    }
    Ok(())
}

/// Whether the latest reading shows the application at the asked depth.
fn at_depth(latest: Option<LevelSample>, own: f32, depth: f32) -> bool {
    latest
        .and_then(|sample| sample.level)
        .is_some_and(|level| own > 0.0 && level / own <= depth + STOP_MARGIN)
}

/// Whether `level` is back to `own`.
fn restored(level: Option<f32>, own: f32) -> bool {
    level.is_some_and(|level| (level - own).abs() <= RESTORED_MARGIN)
}

fn shown(level: Option<f32>) -> String {
    level.map_or_else(|| "unknown".to_owned(), |level| format!("{level:.2}"))
}

/// Readings timed from `origin`.
fn relative(samples: &[LevelSample], origin: Instant) -> Vec<Reading> {
    samples
        .iter()
        .map(|sample| Reading {
            at: signed_seconds(origin, sample.at),
            level: sample.level,
        })
        .collect()
}

fn wait_for_switch_off(
    events: &Receiver<EngineEvent>,
    report: &mut Report,
) -> Result<(), CommandError> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_at_depth_and_checks_the_restore() {
        let sample = |level| {
            Some(LevelSample {
                at: Instant::now(),
                level: Some(level),
            })
        };
        assert!(at_depth(sample(0.2), 0.8, 0.25));
        assert!(!at_depth(sample(0.5), 0.8, 0.25));
        assert!(!at_depth(None, 0.8, 0.25));
        assert!(restored(Some(0.79), 0.8));
        assert!(!restored(Some(0.5), 0.8));
        assert!(!restored(None, 0.8));
    }
}
