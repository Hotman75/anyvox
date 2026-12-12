//! File → CABLE Input → CABLE Output → file, through the real adapters:
//! the recording must match the file sample for sample (no gap) and the
//! cable latency is measured. Needs VB-Cable; ignored by default: run with
//! `cargo test -p anyvox-audio-win --test cable_loop_vm -- --ignored --nocapture`.

use std::fmt::Write as _;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use anyvox_audio_win::{EndpointCapture, EndpointRender, VbCableVirtualMic};
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::source::AudioSource;
use anyvox_core::ports::stream_health::StreamState;
use anyvox_core::ports::virtual_mic::{VirtualMic, VirtualMicStatus};
use anyvox_testkit::onset::first_onset;
use anyvox_testkit::signals::{concat, silence, speech_like, white_noise};
use anyvox_testkit::wav::{read_wav, write_wav};

const RATE: u32 = 48_000;
const BLOCK: usize = 480;
/// Audio kept queued in the sink while feeding it: 40 ms.
const LEAD: usize = 1_920;
const ONSET: f32 = 0.05;
/// One step of 16-bit quantisation, since the file is 16-bit.
const TOLERANCE: f32 = 2.0 / 32_768.0;

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn seconds(samples: usize) -> Duration {
    Duration::from_secs_f64(samples as f64 / f64::from(RATE))
}

/// Three noise bursts (for latency), then speech-like audio.
fn source_file(dir: &Path) -> (Vec<f32>, Vec<usize>) {
    let mut parts = vec![silence(RATE, ms(300))];
    let mut bursts = Vec::new();
    let mut at = parts[0].len();
    for seed in 0..3 {
        bursts.push(at);
        let burst = white_noise(RATE, 0.5, ms(150), seed);
        let gap = silence(RATE, ms(450));
        at += burst.len() + gap.len();
        parts.push(burst);
        parts.push(gap);
    }
    parts.push(speech_like(RATE, Duration::from_secs(2), 7));
    parts.push(silence(RATE, ms(300)));
    let refs: Vec<&[f32]> = parts.iter().map(Vec::as_slice).collect();
    let signal = concat(&refs);

    let path = dir.join("anyvox-cable-loop-in.wav");
    write_wav(&path, RATE, &signal).expect("write input file");
    let file = read_wav(&path).expect("read input file");
    assert_eq!(file.sample_rate, RATE);
    (file.samples, bursts)
}

#[test]
#[ignore = "needs VB-Cable"]
fn file_through_the_cable_without_gaps() {
    let dir = std::env::temp_dir();
    let (input, bursts) = source_file(&dir);

    let mic = VbCableVirtualMic::new();
    let VirtualMicStatus::Ready { render_device, .. } = mic.status().expect("status") else {
        panic!("VB-Cable not detected");
    };
    let capture_device = mic.capture_device().expect("capture end").expect("present");

    let mut source = EndpointCapture::open(&capture_device).expect("open cable output");
    let mut sink = EndpointRender::open(&render_device).expect("open cable input");

    // Let both streams settle, then drop what was recorded so far.
    thread::sleep(ms(100));
    let mut scratch = vec![0.0; RATE as usize];
    while source.read(&mut scratch) > 0 {}

    let silence_block = [0.0_f32; BLOCK];
    let mut written = 0;
    let mut plays: Vec<(usize, Instant)> = Vec::new();
    let mut captured: Vec<f32> = Vec::new();
    let mut reads: Vec<(usize, Instant)> = Vec::new();
    let wanted = input.len() + RATE as usize / 2;
    let started = Instant::now();
    while captured.len() < wanted && started.elapsed() < Duration::from_secs(20) {
        loop {
            let queued = sink.fill().queued;
            if queued >= LEAD {
                break;
            }
            let chunk = if written < input.len() {
                &input[written..(written + BLOCK).min(input.len())]
            } else {
                &silence_block[..]
            };
            let now = Instant::now();
            let accepted = sink.write(chunk);
            if written < input.len() {
                plays.push((written, now + seconds(queued)));
                written += accepted;
            }
            if accepted == 0 {
                break;
            }
        }
        let got = source.read(&mut scratch);
        if got > 0 {
            captured.extend_from_slice(&scratch[..got]);
            reads.push((captured.len(), Instant::now()));
        }
        thread::sleep(ms(2));
    }

    let capture_health = source.health();
    let render_health = sink.health();
    let sink_capacity = sink.fill().capacity;
    drop(sink);
    drop(source);
    write_wav(dir.join("anyvox-cable-loop-out.wav"), RATE, &captured).expect("write output file");

    // Alignment on the first burst, then a sample-by-sample comparison.
    let in_onset = first_onset(&input, ONSET).expect("input onset");
    let out_onset = first_onset(&captured, ONSET).expect("nothing came out of the cable");
    assert!(out_onset >= in_onset, "output starts before the input");
    let offset = out_onset - in_onset;
    assert!(
        captured.len() >= offset + input.len(),
        "recording too short"
    );
    let mut worst = 0.0_f32;
    let mut first_mismatch = None;
    for (index, (expected, actual)) in input.iter().zip(&captured[offset..]).enumerate() {
        let diff = (expected - actual).abs();
        if diff > TOLERANCE && first_mismatch.is_none() {
            first_mismatch = Some(index);
        }
        worst = worst.max(diff);
    }

    // Latency per burst: expected play time against arrival time.
    let mut latencies = Vec::new();
    for &burst in &bursts {
        let (chunk_start, play_at) = *plays
            .iter()
            .rev()
            .find(|(start, _)| *start <= burst)
            .expect("burst was written");
        let played = play_at + seconds(burst - chunk_start);
        let at = burst + offset;
        let (end, read_at) = *reads
            .iter()
            .find(|(end, _)| *end > at)
            .expect("burst was read");
        let arrived = read_at - seconds(end - 1 - at);
        latencies.push(arrived.saturating_duration_since(played).as_secs_f64() * 1000.0);
    }

    let mut report = String::new();
    let _ = writeln!(
        report,
        "samples in: {}, out: {}",
        input.len(),
        captured.len()
    );
    let _ = writeln!(report, "alignment offset: {offset} samples");
    let _ = writeln!(
        report,
        "sink capacity (ring + engine): {} samples",
        sink_capacity
    );
    let _ = writeln!(
        report,
        "worst sample difference: {worst:e} (first mismatch: {first_mismatch:?})"
    );
    let _ = writeln!(
        report,
        "glitches: capture {}, render {}",
        capture_health.glitched_samples, render_health.glitched_samples
    );
    let _ = writeln!(
        report,
        "states: capture {:?}, render {:?}",
        capture_health.state, render_health.state
    );
    let _ = writeln!(report, "cable latency per burst (ms): {latencies:.1?}");
    std::fs::write(dir.join("anyvox-cable-loop-report.txt"), &report).expect("write report");
    #[allow(clippy::print_stderr)]
    {
        eprintln!("{report}");
    }

    assert_eq!(first_mismatch, None, "gap or corruption in the cable loop");
    assert_eq!(capture_health.glitched_samples, 0);
    assert_eq!(render_health.glitched_samples, 0);
    assert_eq!(capture_health.state, StreamState::Running);
    assert_eq!(render_health.state, StreamState::Running);
}
