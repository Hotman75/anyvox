//! Per-application capture through the real adapters: a PowerShell process
//! plays an 880 Hz tone while this test process plays a 660 Hz tone on the
//! same endpoint; the capture of PowerShell must hold only the first one.
//! Then PowerShell is closed and started again: the capture must attach
//! again by itself. Needs a playback endpoint (the VM has VB-Cable);
//! ignored by default: run with
//! `cargo test -p anyvox-audio-win --test app_capture_vm -- --ignored --nocapture`.

#![allow(clippy::print_stderr)]

use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyvox_audio_win::{
    AppCapture, EndpointCapture, EndpointRender, WasapiAppCatalog, WasapiDeviceCatalog,
};
use anyvox_core::ports::app_audio::{AppAudioCatalog, AppId};
use anyvox_core::ports::devices::{DeviceCatalog, DeviceFlow};
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::source::AudioSource;
use anyvox_testkit::signals::sine;
use anyvox_testkit::wav::write_wav;

const RATE: u32 = 48_000;
/// Played by PowerShell: 2 s of it loop without a click (whole periods).
const APP_TONE: f32 = 880.0;
/// Played by this test process at the same time.
const OTHER_TONE: f32 = 660.0;
const AMPLITUDE: f32 = 0.5;
/// Below this amplitude a tone counts as absent: −40 dB under the tones.
const ABSENT: f32 = AMPLITUDE / 100.0;
/// Above this amplitude a tone counts as present (the app volume may be
/// lower than 100 %).
const PRESENT: f32 = AMPLITUDE / 10.0;

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

/// Amplitude of `frequency` in `samples` (Goertzel).
fn tone_amplitude(samples: &[f32], frequency: f32) -> f32 {
    let omega = 2.0 * PI * frequency / RATE as f32;
    let coeff = 2.0 * omega.cos();
    let (mut s1, mut s2) = (0.0_f32, 0.0_f32);
    for &sample in samples {
        let s0 = sample + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    2.0 * power.max(0.0).sqrt() / samples.len() as f32
}

/// The tone file PowerShell plays.
fn app_tone_file() -> PathBuf {
    let path = std::env::temp_dir().join("anyvox-app-capture-880.wav");
    write_wav(&path, RATE, &sine(RATE, APP_TONE, AMPLITUDE, ms(2_000))).expect("write tone");
    path
}

/// A PowerShell process looping the file; killed when dropped.
struct Player(Child);

impl Player {
    fn start(file: &Path) -> Self {
        let script = format!(
            "$p = New-Object System.Media.SoundPlayer '{}'; $p.PlayLooping(); Start-Sleep 120",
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

    fn stop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

/// This process playing the other tone on `device` until dropped.
struct Tone {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Tone {
    fn start(mut sink: EndpointRender) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            let period = sine(RATE, OTHER_TONE, AMPLITUDE, ms(1_000));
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

impl Drop for Tone {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Waits until `check` holds, polling, for at most `limit`.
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
fn record(source: &mut impl AudioSource, length: Duration) -> Vec<f32> {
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

fn tones(samples: &[f32]) -> (f32, f32) {
    (
        tone_amplitude(samples, APP_TONE),
        tone_amplitude(samples, OTHER_TONE),
    )
}

#[test]
#[ignore = "needs a playback endpoint (VM with VB-Cable)"]
fn captures_only_the_application_and_follows_its_restart() {
    let file = app_tone_file();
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

    let mut player = Player::start(&file);
    let _tone = Tone::start(EndpointRender::open(&render).expect("open playback"));
    let app = find_powershell(&catalog);
    eprintln!("application: {app}");

    // Control: the endpoint itself carries both tones.
    let mut mix = EndpointCapture::open(&render).expect("open endpoint loopback");
    thread::sleep(ms(500));
    let (app_in_mix, other_in_mix) = tones(&record(&mut mix, ms(1_500)));
    drop(mix);
    eprintln!("endpoint: {APP_TONE} Hz {app_in_mix:.4}, {OTHER_TONE} Hz {other_in_mix:.4}");
    assert!(
        app_in_mix > PRESENT && other_in_mix > PRESENT,
        "both tones play"
    );

    // The application alone.
    let mut capture: AppCapture = catalog.open_app_capture(&app).expect("open app capture");
    thread::sleep(ms(500));
    let samples = record(&mut capture, ms(3_000));
    let (app_level, other_level) = tones(&samples);
    let status = capture.status();
    eprintln!(
        "capture: {} samples, {APP_TONE} Hz {app_level:.4}, {OTHER_TONE} Hz {other_level:.5}, {status:?}, {:?}",
        samples.len(),
        capture.health()
    );
    assert!(samples.len() >= RATE as usize * 5 / 2, "audio keeps coming");
    assert!(app_level > PRESENT, "the application is heard");
    assert!(other_level < ABSENT, "the other process is not heard");
    assert!(status.attached && !status.silent);

    // Closed: detached and silent.
    player.stop();
    assert!(
        wait_for(Duration::from_secs(3), || !capture.status().attached),
        "the end of the process is seen"
    );
    assert!(capture.status().silent);
    eprintln!(
        "after close: {:?}, {:?}",
        capture.status(),
        capture.health()
    );

    // Started again: attached again, same identifier.
    let _player = Player::start(&file);
    let reattached = wait_for(Duration::from_secs(20), || {
        let status = capture.status();
        status.attached && status.reattachments >= 1
    });
    assert!(reattached, "attached again: {:?}", capture.status());
    thread::sleep(ms(500));
    let (app_level, other_level) = tones(&record(&mut capture, ms(1_500)));
    eprintln!(
        "after restart: {APP_TONE} Hz {app_level:.4}, {OTHER_TONE} Hz {other_level:.5}, {:?}",
        capture.status()
    );
    assert!(app_level > PRESENT, "the restarted application is heard");
    assert!(other_level < ABSENT, "still only the application");
}
