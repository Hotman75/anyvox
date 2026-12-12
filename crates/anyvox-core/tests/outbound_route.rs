//! J1-6: outbound pipeline. Switching between translation and original voice
//! never jumps; outside a fade the original passes bit for bit; blocks of
//! zeros from the service are never activity.

use std::time::Duration;

use anyvox_core::api::snapshot::OutputRoute;
use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::convert::f32_to_pcm16;
use anyvox_core::audio::format::{BLOCK_SAMPLES, DOWNLINK_SAMPLE_RATE, INTERNAL_SAMPLE_RATE};
use anyvox_core::pipeline::outbound::{Outbound, OutboundConfig};
use anyvox_core::pipeline::uplink::UplinkRoute;
use anyvox_core::vad::energy::EnergyVad;
use anyvox_testkit::assert_audio::{assert_finite, assert_silent, rms};
use anyvox_testkit::signals;

const AMPLITUDE: f32 = 0.5;

fn outbound() -> Outbound {
    Outbound::new(Box::new(EnergyVad::default()), OutboundConfig::default())
}

fn block_at(signal: &[f32], index: usize) -> AudioBlock {
    let start = (index * BLOCK_SAMPLES) % signal.len();
    let mut block = AudioBlock::silence();
    for (i, s) in block.samples_mut().iter_mut().enumerate() {
        *s = signal[(start + i) % signal.len()];
    }
    block
}

fn translation_pcm(frequency: f32, duration: Duration) -> Vec<i16> {
    let tone = signals::sine(DOWNLINK_SAMPLE_RATE, frequency, AMPLITUDE, duration);
    let mut pcm = vec![0; tone.len()];
    f32_to_pcm16(&tone, &mut pcm);
    pcm
}

fn largest_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn switching_routes_never_jumps() {
    let mic = signals::sine(
        INTERNAL_SAMPLE_RATE,
        440.0,
        AMPLITUDE,
        Duration::from_secs(1),
    );
    let mut outbound = outbound();
    assert!(outbound.push_translation(&translation_pcm(440.0, Duration::from_secs(10))));

    // Route changes, including one in the middle of a fade.
    let switches = [
        (30, OutputRoute::Translation),
        (31, OutputRoute::Original),
        (60, OutputRoute::Translation),
        (100, OutputRoute::Silence),
        (130, OutputRoute::Translation),
        (131, OutputRoute::Silence),
        (160, OutputRoute::Original),
    ];
    let mut played = Vec::new();
    let mut out = AudioBlock::silence();
    for index in 0..300 {
        if let Some(&(_, route)) = switches.iter().find(|(at, _)| *at == index) {
            outbound.set_output(route);
        }
        outbound.process(&block_at(&mic, index), UplinkRoute::Discard, None, &mut out);
        played.extend_from_slice(out.samples());
    }
    assert_finite(&played);
    // A 440 Hz sine at 0.5 moves at most 0.029 per sample; a 20 ms fade
    // adds at most 1/960 per sample.
    let step = largest_step(&played);
    assert!(step < 0.035, "the output jumps by {step}");
    assert_eq!(outbound.output(), OutputRoute::Original);
}

#[test]
fn original_voice_passes_bit_for_bit_outside_fades() {
    let mic = signals::speech_like(INTERNAL_SAMPLE_RATE, Duration::from_secs(3), 21);
    let mut outbound = outbound();
    outbound.push_translation(&translation_pcm(1_000.0, Duration::from_secs(5)));
    let mut out = AudioBlock::silence();

    let mut check = |outbound: &mut Outbound, index: usize, exact: bool| {
        let block = block_at(&mic, index);
        outbound.process(&block, UplinkRoute::Discard, None, &mut out);
        if exact {
            let same = block
                .samples()
                .iter()
                .zip(out.samples())
                .all(|(a, b)| a.to_bits() == b.to_bits());
            assert!(same, "block {index} altered");
        }
    };
    for index in 0..100 {
        check(&mut outbound, index, true);
    }
    outbound.set_output(OutputRoute::Translation);
    for index in 100..150 {
        check(&mut outbound, index, false);
    }
    outbound.set_output(OutputRoute::Original);
    // 20 ms of fade, then exact again.
    for index in 150..152 {
        check(&mut outbound, index, false);
    }
    for index in 152..300 {
        check(&mut outbound, index, true);
    }
}

#[test]
fn translation_is_played_at_its_level() {
    let mic = signals::speech_like(INTERNAL_SAMPLE_RATE, Duration::from_secs(2), 22);
    let mut outbound = outbound();
    outbound.set_output(OutputRoute::Translation);
    let translation = translation_pcm(1_000.0, Duration::from_secs(2));
    let mut played = Vec::new();
    let mut out = AudioBlock::silence();
    for index in 0..200 {
        // 100 ms packets, as the service sends them.
        if index % 10 == 0 {
            let start = index / 10 * 2_400;
            outbound.push_translation(&translation[start..start + 2_400]);
        }
        outbound.process(&block_at(&mic, index), UplinkRoute::Discard, None, &mut out);
        played.extend_from_slice(out.samples());
    }
    assert_eq!(outbound.downlink().playback().overflowed(), 0);
    // Skip the prefill and the filter start.
    let steady = &played[INTERNAL_SAMPLE_RATE as usize / 5..];
    let gain = 20.0 * (rms(steady) / (AMPLITUDE / 2.0_f32.sqrt())).log10();
    assert!(gain.abs() <= 0.5, "translation played at {gain} dB");
}

#[test]
fn zero_blocks_from_the_service_are_not_activity() {
    let mut outbound = outbound();
    outbound.set_output(OutputRoute::Translation);
    let zeros = [0_i16; 2_400];
    let dither: Vec<i16> = (0..2_400)
        .map(|i| if i % 2 == 0 { 20 } else { -20 })
        .collect();
    assert!(!outbound.push_translation(&zeros));
    assert!(!outbound.push_translation(&dither));
    assert_eq!(outbound.downlink().silent_packets(), 2);
    assert_eq!(outbound.downlink().playback().queued(), 0);

    let mic = AudioBlock::silence();
    let mut out = AudioBlock::silence();
    for _ in 0..20 {
        let report = outbound.process(&mic, UplinkRoute::Discard, None, &mut out);
        assert_eq!(report.translation_samples, 0);
        assert_silent(out.samples(), 0.0);
    }

    let speech = translation_pcm(300.0, Duration::from_millis(100));
    assert!(outbound.push_translation(&speech));
    assert_eq!(outbound.downlink().silent_packets(), 2);
}
