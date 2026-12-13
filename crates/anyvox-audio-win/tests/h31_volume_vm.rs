//! H31 probe ("listen" mode): an application lowered through its own
//! session volume is still captured by process loopback, and multiplying
//! the capture back by the inverse of the volume gives the original back
//! with a usable signal-to-noise ratio.
//!
//! A PowerShell process loops a 1 kHz tone, then a speech-like signal (or
//! the WAV file named by `ANYVOX_H31_SPEECH`); for each volume from 100 %
//! to 5 % set with [`WasapiAppVolume`], the capture of PowerShell gives:
//! the level captured, the compensating gain needed (against 100 %), and,
//! on the tone, the signal-to-noise ratio (unchanged by the compensation,
//! a plain multiplication in floating point). This test process plays a
//! 660 Hz tone on the same endpoint meanwhile, standing for Anyvox's own
//! playback: it must never be in the capture (no echo).
//!
//! Needs a playback endpoint (the VM has VB-Cable); ignored by default:
//! `cargo test -p anyvox-audio-win --test h31_volume_vm -- --ignored --nocapture`.

#![allow(clippy::print_stderr)]

use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyvox_audio_win::{
    AppCapture, EndpointRender, WasapiAppCatalog, WasapiAppVolume, WasapiDeviceCatalog,
};
use anyvox_core::ports::app_audio::{AppAudioCatalog, AppId};
use anyvox_core::ports::app_levels::AppLevels;
use anyvox_core::ports::app_volume::AppVolume;
use anyvox_core::ports::devices::{DeviceCatalog, DeviceFlow};
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::source::AudioSource;
use anyvox_testkit::signals::{sine, speech_like};
use anyvox_testkit::wav::{read_wav, write_wav};

const RATE: u32 = 48_000;
/// Played by PowerShell: 2 s of it loop without a click (whole periods).
const APP_TONE: f32 = 1_000.0;
/// Played by this test process, standing for Anyvox's playback.
const OWN_TONE: f32 = 660.0;
const AMPLITUDE: f32 = 0.5;
/// Volumes of the application probed, from its own level down to the floor.
const VOLUMES: [f32; 7] = [1.0, 0.75, 0.5, 0.25, 0.15, 0.10, 0.05];
/// Windows of 100 ms: a whole number of periods of both tones.
const WINDOW: usize = RATE as usize / 10;

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

/// Amplitude of `frequency` in `samples` (Goertzel).
fn tone_amplitude(samples: &[f32], frequency: f32) -> f32 {
    let omega = 2.0 * PI * frequency / RATE as f32;
    let coeff = 2.0 * omega.cos();
    let (mut s1, mut s2) = (0.0_f64, 0.0_f64);
    let coeff = f64::from(coeff);
    for &sample in samples {
        let s0 = f64::from(sample) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    (2.0 * power.max(0.0).sqrt() / samples.len() as f64) as f32
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|s| f64::from(*s).powi(2)).sum();
    (sum / samples.len() as f64).sqrt() as f32
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.max(1e-12).log10()
}

/// Signal-to-noise ratio of the tone in one window, in dB: the tone's power
/// against everything else.
fn tone_snr(window: &[f32]) -> f32 {
    let amplitude = tone_amplitude(window, APP_TONE);
    let signal = amplitude * amplitude / 2.0;
    let total = rms(window).powi(2);
    let noise = (total - signal).max(1e-20);
    10.0 * (signal / noise).log10()
}

/// Median of the per-window signal-to-noise ratios (a loop boundary of the
/// player spoils one window, not the measure).
fn median_snr(samples: &[f32]) -> f32 {
    let mut values: Vec<f32> = samples
        .as_chunks::<WINDOW>()
        .0
        .iter()
        .filter(|w| tone_amplitude(w.as_slice(), APP_TONE) > 1e-6)
        .map(|w| tone_snr(w.as_slice()))
        .collect();
    if values.is_empty() {
        return f32::NAN;
    }
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}

/// A PowerShell process looping `file`; killed when dropped.
struct Player(Child);

impl Player {
    fn start(file: &Path) -> Self {
        let script = format!(
            "$p = New-Object System.Media.SoundPlayer '{}'; $p.PlayLooping(); Start-Sleep 300",
            file.display()
        );
        let child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start PowerShell");
        Self(child)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// This process playing the 660 Hz tone on the endpoint until dropped.
struct OwnTone {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl OwnTone {
    fn start(mut sink: EndpointRender) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            let period = sine(RATE, OWN_TONE, AMPLITUDE, ms(1_000));
            let mut at = 0;
            while !flag.load(Ordering::Acquire) {
                let fill = sink.fill();
                if fill.queued < fill.capacity / 2 {
                    let wanted = (fill.capacity / 2).min(period.len() - at);
                    at = (at + sink.write(&period[at..at + wanted])) % period.len();
                }
                thread::sleep(ms(5));
            }
        });
        Self {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for OwnTone {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Sets the application back to its own level when dropped, even if an
/// assertion fails half-way.
struct Restore<'a> {
    volume: &'a WasapiAppVolume,
    app: AppId,
    levels: AppLevels,
}

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        let _ = self.volume.write(&self.app, &self.levels);
    }
}

fn wait_for(limit: Duration, mut check: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + limit;
    while Instant::now() < until {
        if check() {
            return true;
        }
        thread::sleep(ms(100));
    }
    check()
}

/// The PowerShell application, once it has an audio session.
fn find_powershell(catalog: &WasapiAppCatalog) -> AppId {
    let mut found = None;
    let listed = wait_for(Duration::from_secs(15), || {
        found = catalog.list().expect("list").into_iter().find(|app| {
            Path::new(app.id.as_str())
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("powershell.exe"))
        });
        found.is_some()
    });
    assert!(listed, "PowerShell never showed an audio session");
    found.map(|app| app.id).expect("found")
}

/// Drops what is queued, then records `length`.
fn record(source: &mut AppCapture, length: Duration) -> Vec<f32> {
    let mut block = vec![0.0; RATE as usize];
    while source.read(&mut block) > 0 {}
    let mut out = Vec::new();
    let started = Instant::now();
    while started.elapsed() < length {
        thread::sleep(ms(20));
        loop {
            let read = source.read(&mut block);
            if read == 0 {
                break;
            }
            out.extend_from_slice(&block[..read]);
        }
    }
    out
}

/// One volume probed.
struct Row {
    volume: f32,
    level: f32,
    needed_gain: f32,
    snr: Option<f32>,
    /// The 660 Hz of this process in the capture; measured on the tone only
    /// (speech has energy of its own there).
    own: Option<f32>,
}

/// Length of the loop `file` plays, in samples at [`RATE`].
fn loop_samples(file: &Path) -> usize {
    let audio = read_wav(file).expect("readable WAV");
    let seconds = audio.samples.len() as f64 / f64::from(audio.sample_rate);
    (seconds * f64::from(RATE)).round() as usize
}

/// Plays `file` from PowerShell and probes every volume; `tone` when the
/// file is the 1 kHz tone (level and SNR measured on it), speech otherwise
/// (level as RMS over exactly two loops of the file, whatever their phase).
fn probe(
    file: &Path,
    tone: bool,
    catalog: &WasapiAppCatalog,
    volume: &WasapiAppVolume,
) -> Vec<Row> {
    let span = 2 * loop_samples(file);
    let _player = Player::start(file);
    let app = find_powershell(catalog);
    let own = volume
        .read(&app)
        .expect("read volume")
        .expect("PowerShell has a session");
    let own_level = own.loudest();
    let _restore = Restore {
        volume,
        app: app.clone(),
        levels: own.clone(),
    };
    let mut capture = catalog.open_app_capture(&app).expect("open app capture");
    thread::sleep(ms(500));

    let mut rows = Vec::new();
    let mut reference = None;
    for &v in &VOLUMES {
        assert!(volume.write(&app, &own.scaled(v)).expect("write volume"));
        thread::sleep(ms(300));
        let length = ms((span as u64 * 1_000).div_ceil(u64::from(RATE)) + 300);
        let recorded = record(&mut capture, length);
        let samples = &recorded[recorded.len().saturating_sub(span)..];
        let level = if tone {
            tone_amplitude(samples, APP_TONE)
        } else {
            rms(samples)
        };
        let reference = *reference.get_or_insert(level);
        rows.push(Row {
            volume: v,
            level,
            needed_gain: reference / level.max(1e-12),
            snr: tone.then(|| median_snr(samples)),
            own: tone.then(|| tone_amplitude(samples, OWN_TONE)),
        });
    }
    let back = volume.read(&app).expect("read").expect("session").loudest();
    drop(_restore);
    let restored = volume.read(&app).expect("read").expect("session").loudest();
    eprintln!("own level {own_level:.3}, at the floor {back:.3}, restored {restored:.3}");
    assert!((restored - own_level).abs() < 0.01, "volume restored");
    rows
}

fn print(title: &str, rows: &[Row]) {
    eprintln!("\n{title}");
    eprintln!(
        "| Volume | Niveau capté | Écart (dB) | Gain compensé nécessaire | 1/volume | RSB après compensation (dB) | 660 Hz (écho) |"
    );
    eprintln!("|---|---|---|---|---|---|---|");
    let first = rows.first().map_or(1.0, |r| r.level);
    for row in rows {
        eprintln!(
            "| {:.0} % | {:.5} | {:+.1} | {:.2} | {:.2} | {} | {} |",
            row.volume * 100.0,
            row.level,
            db(row.level / first),
            row.needed_gain,
            1.0 / row.volume,
            row.snr
                .map_or_else(|| "-".to_owned(), |s| format!("{s:.1}")),
            row.own
                .map_or_else(|| "-".to_owned(), |o| format!("{o:.6}")),
        );
    }
}

/// Speech file: `ANYVOX_H31_SPEECH`, or a synthetic one.
fn speech_file() -> PathBuf {
    if let Some(path) = std::env::var_os("ANYVOX_H31_SPEECH") {
        return PathBuf::from(path);
    }
    let path = std::env::temp_dir().join("anyvox-h31-speech.wav");
    write_wav(&path, RATE, &speech_like(RATE, ms(3_000), 31)).expect("write speech");
    path
}

#[test]
#[ignore = "needs a playback endpoint (VM with VB-Cable)"]
fn lowered_application_is_captured_and_compensated() {
    let devices = WasapiDeviceCatalog::new().expect("devices");
    let render = devices
        .default_device(DeviceFlow::Render)
        .expect("default playback")
        .expect("a playback endpoint");
    let catalog = WasapiAppCatalog::new().expect("app catalog");
    assert!(
        catalog.is_supported(),
        "per-application capture unsupported"
    );
    let volume = WasapiAppVolume::new().expect("app volume");
    let _own = OwnTone::start(EndpointRender::open(&render).expect("open playback"));

    let tone_file = std::env::temp_dir().join("anyvox-h31-1000.wav");
    write_wav(
        &tone_file,
        RATE,
        &sine(RATE, APP_TONE, AMPLITUDE, ms(2_000)),
    )
    .expect("write tone");
    let tone = probe(&tone_file, true, &catalog, &volume);
    print("Son 1 kHz", &tone);
    let speech = probe(&speech_file(), false, &catalog, &volume);
    print("Parole", &speech);

    for row in tone.iter().chain(&speech) {
        assert!(row.level > 0.0, "captured at {} %", row.volume * 100.0);
        if let Some(own) = row.own {
            assert!(
                own < AMPLITUDE / 1_000.0,
                "own playback in the capture at {} %: {own}",
                row.volume * 100.0,
            );
        }
    }
}
