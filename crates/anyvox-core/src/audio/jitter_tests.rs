//! Tests of the playback buffer.

use super::*;

fn small() -> PlaybackBuffer {
    PlaybackBuffer::new(JitterConfig {
        capacity: Duration::from_millis(100),
        prefill: Duration::from_millis(10),
        backlog_alert: Duration::from_millis(50),
        purge_fade: Duration::from_millis(1),
        start_deadline: Duration::from_secs(1),
        resume_level: Duration::from_millis(10),
        resume_wait: Duration::from_secs(1),
        edge_fade: Duration::ZERO,
        margin: MarginConfig::default(),
    })
}

#[test]
fn waits_for_prefill_then_plays_in_order() {
    let mut buffer = small();
    let mut out = [1.0; 480];
    buffer.push(&[0.5; 300]);
    assert_eq!(buffer.pull(&mut out), 0);
    assert!(out.iter().all(|s| *s == 0.0));
    let ramp: Vec<f32> = (0..300).map(|i| i as f32 / 1_000.0).collect();
    buffer.push(&ramp);
    assert_eq!(buffer.pull(&mut out), 480);
    assert!(out[..300].iter().all(|s| *s == 0.5));
    assert_eq!(&out[300..], &ramp[..180]);
    assert_eq!(buffer.pull(&mut out), 120);
    assert_eq!(&out[..120], &ramp[180..]);
    assert!(out[120..].iter().all(|s| *s == 0.0));
    assert!(!buffer.is_playing());
}

#[test]
fn overflow_is_counted() {
    let mut buffer = small();
    assert_eq!(buffer.push(&[0.1; 6_000]), 4_800);
    assert_eq!(buffer.overflowed(), 1_200);
    assert!(buffer.is_backlogged());
    assert_eq!(buffer.backlog(), Duration::from_millis(100));
}

#[test]
fn purge_fades_out_then_empties() {
    let mut buffer = small();
    buffer.push(&[1.0; 2_000]);
    let mut out = [0.0; 480];
    buffer.pull(&mut out);
    buffer.purge();
    assert_eq!(buffer.queued(), 48);
    assert_eq!(buffer.pull(&mut out), 48);
    assert!(out[..48].windows(2).all(|w| w[1] <= w[0]));
    assert!(out[0] < 1.0 && out[47] == 0.0);
    assert!(out[48..].iter().all(|s| *s == 0.0));

    buffer.push(&[0.25; 480]);
    assert_eq!(buffer.pull(&mut out), 480);
    assert!(out.iter().all(|s| *s == 0.25));
}

fn responding() -> PlaybackBuffer {
    let mut buffer = small();
    buffer.set_in_response(true);
    buffer
}

#[test]
fn a_buffer_run_dry_inside_a_response_is_one_gap() {
    let mut buffer = responding();
    let mut out = [0.0; 480];
    buffer.push(&[0.5; 480]);
    assert_eq!(buffer.pull(&mut out), 480);
    // Dry for 30 ms, then audio comes back and playback resumes.
    for _ in 0..3 {
        assert_eq!(buffer.pull(&mut out), 0);
    }
    buffer.push(&[0.5; 960]);
    assert_eq!(buffer.pull(&mut out), 480);
    assert_eq!(buffer.pull(&mut out), 480);
    let stats = buffer.stats();
    assert_eq!(stats.gaps, 1);
    assert_eq!(stats.gap_ms, 30);
}

#[test]
fn silence_before_the_first_sound_is_not_a_gap() {
    let mut buffer = responding();
    let mut out = [0.0; 480];
    for _ in 0..20 {
        buffer.pull(&mut out);
    }
    buffer.push(&[0.5; 960]);
    assert_eq!(buffer.pull(&mut out), 480);
    assert_eq!(buffer.stats().gaps, 0);
}

#[test]
fn a_dry_spell_after_the_response_is_not_a_gap() {
    let mut buffer = responding();
    let mut out = [0.0; 480];
    buffer.push(&[0.5; 480]);
    buffer.pull(&mut out);
    buffer.pull(&mut out);
    buffer.set_in_response(false);
    buffer.push(&[0.5; 960]);
    buffer.pull(&mut out);
    assert_eq!(buffer.stats().gaps, 0);
}

#[test]
fn purge_before_playing_drops_everything() {
    let mut buffer = small();
    buffer.push(&[1.0; 100]);
    buffer.purge();
    assert_eq!(buffer.queued(), 0);
}

/// One 10 ms tick of the processing thread at 48 kHz.
const TICK: usize = 480;
/// One block of translated audio (250 ms at 48 kHz).
const BLOCK: usize = 12_000;
/// Samples per millisecond at 48 kHz.
const MS: usize = 48;

fn nominal() -> PlaybackBuffer {
    let mut buffer = PlaybackBuffer::new(JitterConfig::default());
    buffer.set_in_response(true);
    buffer
}

fn tick(buffer: &mut PlaybackBuffer) -> [f32; TICK] {
    let mut out = [0.0; TICK];
    buffer.pull(&mut out);
    out
}

#[test]
fn default_prefill_waits_for_the_second_block() {
    let mut buffer = nominal();
    buffer.push(&[0.5; BLOCK]);
    for _ in 0..25 {
        assert!(tick(&mut buffer).iter().all(|s| *s == 0.0));
    }
    buffer.push(&[0.5; BLOCK]);
    assert!(tick(&mut buffer).iter().any(|s| *s != 0.0));
    assert!(buffer.is_playing());
}

#[test]
fn a_single_block_response_plays_within_350_ms() {
    let mut buffer = nominal();
    buffer.push(&[0.5; BLOCK]);
    let mut heard = Vec::new();
    for _ in 0..100 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    let first = heard.iter().position(|s| *s != 0.0).expect("block played");
    assert!(first <= 350 * MS, "started after {} ms", first / MS);
    // Played whole: every sample of the block came out, none skipped.
    let played = heard.iter().filter(|s| **s != 0.0).count();
    assert_eq!(played, BLOCK, "faded at both ends, none silenced");
}

#[test]
fn resumes_at_150_ms_of_reserve() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK]);
    while buffer.queued() > 0 {
        tick(&mut buffer);
    }
    tick(&mut buffer);
    buffer.push(&[0.5; 100 * MS]);
    assert_eq!(buffer.pull(&mut [0.0; TICK]), 0);
    buffer.push(&[0.5; 50 * MS]);
    assert_eq!(buffer.pull(&mut [0.0; TICK]), TICK);
}

#[test]
fn resumes_after_200_ms_of_waiting_below_the_reserve() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK]);
    while buffer.queued() > 0 {
        tick(&mut buffer);
    }
    buffer.push(&[0.5; 100 * MS]);
    let mut waited = 0;
    while buffer.pull(&mut [0.0; TICK]) == 0 {
        waited += 10;
        assert!(waited <= 200, "still waiting after {waited} ms");
    }
    assert_eq!(waited, 200);
}

#[test]
fn a_long_silence_starts_the_next_sound_afresh() {
    let mut buffer = PlaybackBuffer::new(JitterConfig::default());
    buffer.push(&[0.5; 2 * BLOCK]);
    while buffer.queued() > 0 {
        tick(&mut buffer);
    }
    for _ in 0..300 {
        tick(&mut buffer);
    }
    // 3 s later: 150 ms is no longer enough, the full pre-fill is needed.
    buffer.push(&[0.5; 200 * MS]);
    assert_eq!(buffer.pull(&mut [0.0; TICK]), 0);
}

#[test]
fn running_dry_and_resuming_fade_without_a_jump() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK]);
    let mut heard = Vec::new();
    while buffer.queued() > 0 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    for _ in 0..5 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    buffer.push(&[0.5; BLOCK]);
    while buffer.queued() > 0 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    // A 5 ms ramp of a 0.5 signal moves at most 0.5 / 240 per sample.
    let largest_step = heard
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f32, f32::max);
    assert!(largest_step <= 0.5 / 240.0 + 1e-6, "step of {largest_step}");
    // No sample skipped, none faded to zero.
    let played = heard.iter().filter(|s| **s != 0.0).count();
    assert_eq!(played, 3 * BLOCK);
}

#[test]
fn audio_arriving_during_the_run_dry_fade_fades_back_in() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK + 100]);
    let mut heard = Vec::new();
    while buffer.queued() > TICK + 100 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    heard.extend_from_slice(&tick(&mut buffer));
    assert!(buffer.is_playing());
    buffer.push(&[0.5; BLOCK]);
    while buffer.queued() > 0 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    let largest_step = heard
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f32, f32::max);
    assert!(largest_step <= 0.5 / 100.0 + 1e-6, "step of {largest_step}");
    assert_eq!(buffer.stats().gaps, 0);
}

/// The queue nearly empty at the end of a pull, refilled before the next:
/// no run-dry fade was started, the sound goes on at full level.
#[test]
fn a_queue_refilled_in_time_is_not_dipped() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK + 100]);
    let mut heard = Vec::new();
    while buffer.queued() > TICK + 100 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    heard.extend_from_slice(&tick(&mut buffer));
    assert_eq!(buffer.queued(), 100);
    buffer.push(&[0.5; BLOCK]);
    while buffer.queued() > 0 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    let first = heard.iter().position(|s| *s != 0.0).expect("played");
    let last = heard.iter().rposition(|s| *s != 0.0).expect("played");
    let edge = EDGE_FADE.as_millis() as usize * MS;
    assert!(
        heard[first + edge..last - edge].iter().all(|s| *s == 0.5),
        "dipped between the start and end fades"
    );
}

/// A few samples arriving while the queue was already short (within the
/// fade length) are played, not silenced.
#[test]
fn samples_arriving_near_the_run_dry_point_are_heard() {
    let mut buffer = nominal();
    buffer.push(&[0.5; BLOCK]);
    let mut heard = Vec::new();
    let mut out = [0.0; MS];
    while !buffer.is_playing() || buffer.queued() > 150 {
        buffer.pull(&mut out);
        heard.extend_from_slice(&out);
    }
    buffer.push(&[0.5; 30]);
    while buffer.queued() > 0 {
        buffer.pull(&mut out);
        heard.extend_from_slice(&out);
    }
    let played = heard.iter().filter(|s| **s != 0.0).count();
    assert_eq!(played, BLOCK + 30);
}

/// A sound shorter than the fade, started on the deadline or resumed
/// after running dry, is played with a short fade, not muted.
#[test]
fn a_sound_shorter_than_the_fade_is_heard() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 100]);
    let mut heard = Vec::new();
    for _ in 0..40 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    assert_eq!(heard.iter().filter(|s| **s != 0.0).count(), 100);
    // Resumed after running dry inside the response.
    buffer.push(&[0.5; 100]);
    heard.clear();
    for _ in 0..40 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    assert_eq!(heard.iter().filter(|s| **s != 0.0).count(), 100);
    let largest_step = heard
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f32, f32::max);
    assert!(largest_step < 0.5 / 10.0, "step of {largest_step}");
}

/// Blocks of zeros ending a response (kept to play the pause) are not
/// sound coming back: running dry before them is no hole and the margin
/// stays nominal.
#[test]
fn zeros_after_running_dry_are_not_a_hole() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK]);
    for _ in 0..6 {
        while buffer.queued() > 0 {
            tick(&mut buffer);
        }
        for _ in 0..5 {
            tick(&mut buffer);
        }
        buffer.push_packet(&[0.0; BLOCK], false);
        tick(&mut buffer);
    }
    assert_eq!(buffer.stats().gaps, 0);
    assert_eq!(buffer.margin(), Duration::ZERO);
}

/// Sound coming back late in a long dry spell still counts as a hole:
/// waiting to resume does not end the response.
#[test]
fn waiting_to_resume_does_not_end_the_response() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK]);
    while buffer.queued() > 0 {
        tick(&mut buffer);
    }
    // Dry for 1.9 s, then 100 ms of sound waiting to resume (200 ms).
    for _ in 0..190 {
        tick(&mut buffer);
    }
    buffer.push(&[0.5; 100 * MS]);
    let mut waited = 0;
    while buffer.pull(&mut [0.0; TICK]) == 0 {
        waited += 10;
        assert!(waited <= 200, "waits for a fresh pre-fill");
    }
    assert_eq!(buffer.stats().gaps, 1);
}

/// Deterministic delays in `0..=max_ms` (xorshift).
fn delays(max_ms: u64, count: usize, mut seed: u64) -> Vec<u64> {
    (0..count)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % (max_ms + 1)
        })
        .collect()
}

/// Plays 40 blocks sent every 250 ms with up to `jitter_ms` of extra delay
/// each (in order); returns the silent samples between the first and the
/// last sound, and the holes counted.
fn play_with_jitter(jitter_ms: u64, seed: u64) -> (usize, u64) {
    let mut buffer = nominal();
    let mut due = Vec::new();
    let mut previous = 0;
    for (k, delay) in delays(jitter_ms, 40, seed).into_iter().enumerate() {
        let at = (k as u64 * 250 + delay).max(previous);
        due.push(at);
        previous = at;
    }
    let mut heard = Vec::new();
    let mut next = 0;
    let mut now = 0;
    while now < previous + 1_000 {
        while next < due.len() && due[next] <= now {
            buffer.push(&[0.5; BLOCK]);
            next += 1;
        }
        heard.extend_from_slice(&tick(&mut buffer));
        now += 10;
    }
    let first = heard.iter().position(|s| *s != 0.0).unwrap_or(0);
    let last = heard.iter().rposition(|s| *s != 0.0).unwrap_or(0);
    let silent = heard[first..=last].iter().filter(|s| **s == 0.0).count();
    (silent, buffer.stats().gaps)
}

#[test]
fn no_hole_with_up_to_200_ms_of_jitter() {
    for jitter in [0, 150, 200] {
        for seed in 1..=20 {
            assert_eq!(
                play_with_jitter(jitter, seed),
                (0, 0),
                "jitter {jitter} ms, seed {seed}"
            );
        }
    }
}

/// Lets the buffer run dry, stay silent 50 ms, then gives it a block back
/// (a hole, counted once playback resumes).
fn one_hole(buffer: &mut PlaybackBuffer) {
    while buffer.queued() > 0 {
        tick(buffer);
    }
    for _ in 0..5 {
        tick(buffer);
    }
    buffer.push(&[0.5; BLOCK]);
    tick(buffer);
}

#[test]
fn recurring_holes_raise_the_margin_then_a_calm_minute_lowers_it() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK]);
    one_hole(&mut buffer);
    assert_eq!(buffer.stats().gaps, 1);
    assert_eq!(buffer.margin(), Duration::ZERO);
    one_hole(&mut buffer);
    assert_eq!(buffer.stats().gaps, 2);
    assert_eq!(buffer.margin(), Duration::from_millis(100));
    for _ in 0..4 {
        one_hole(&mut buffer);
    }
    while buffer.queued() > 0 {
        tick(&mut buffer);
    }
    assert_eq!(
        buffer.margin(),
        Duration::from_millis(300),
        "ceiling of 600 ms"
    );

    // With the margin, two blocks (500 ms) no longer start a response.
    buffer.set_in_response(false);
    buffer.set_in_response(true);
    buffer.push(&[0.5; 2 * BLOCK]);
    assert_eq!(buffer.pull(&mut [0.0; TICK]), 0);
    buffer.push(&[0.5; BLOCK]);
    assert_eq!(buffer.pull(&mut [0.0; TICK]), TICK);
    while buffer.queued() > 0 {
        tick(&mut buffer);
    }

    for _ in 0..6_000 {
        tick(&mut buffer);
    }
    assert_eq!(buffer.margin(), Duration::ZERO);
    buffer.push(&[0.5; 2 * BLOCK]);
    assert_eq!(
        buffer.pull(&mut [0.0; TICK]),
        TICK,
        "nominal pre-fill again"
    );
}

/// A pause queued at the end of a phrase plays, then the buffer runs dry:
/// the next phrase is no hole and waits for the full pre-fill.
#[test]
fn running_dry_after_a_pause_is_no_hole_and_waits_for_the_prefill() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK]);
    buffer.push_packet(&[0.0; 100 * MS], false);
    while buffer.queued() > 0 {
        tick(&mut buffer);
    }
    for _ in 0..10 {
        tick(&mut buffer);
    }
    buffer.push(&[0.5; 200 * MS]);
    let mut waited = 0;
    while buffer.pull(&mut [0.0; TICK]) == 0 {
        waited += 10;
        assert!(waited <= 350, "starts on the start deadline at the latest");
    }
    assert!(waited >= 300, "not the 150 ms resume: waited {waited} ms");
    assert_eq!(buffer.stats().gaps, 0);
}

/// Audio pushed while a purge fades out does not play at full gain right
/// after the fade: playback stops, then starts on the pre-fill with a
/// fade-in.
#[test]
fn audio_pushed_during_a_purge_waits_and_fades_in() {
    let mut buffer = nominal();
    buffer.push(&[0.5; 2 * BLOCK]);
    tick(&mut buffer);
    buffer.purge();
    buffer.push(&[0.5; 400 * MS]);
    let first = tick(&mut buffer);
    let fade = samples_in(INTERNAL_SAMPLE_RATE, Duration::from_millis(10));
    assert!(first[..fade].windows(2).all(|w| w[1] <= w[0]));
    assert!(
        first[fade..].iter().all(|s| *s == 0.0),
        "stops after the fade"
    );
    assert!(!buffer.is_playing());
    let mut heard = Vec::new();
    for _ in 0..10 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    let start = heard.iter().position(|s| *s != 0.0).expect("plays again");
    assert!(heard[start] < 0.5 / 10.0, "fades in: {}", heard[start]);
    assert_eq!(buffer.stats().gaps, 0);
}

/// Running dry in the pull that started playback: the fade-out overlaps
/// the fade-in (the lower gain applies) instead of being squeezed into what
/// the fade-in leaves; no sample is silenced.
#[test]
fn the_run_dry_fade_overlaps_the_fade_in() {
    let mut buffer = nominal();
    // Starts on the deadline: fade-in over 150 samples, fade-out over 240.
    buffer.push(&[0.5; 300]);
    let mut heard = Vec::new();
    for _ in 0..40 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    let start = heard.iter().position(|s| *s != 0.0).expect("heard");
    let sound = &heard[start..start + 300];
    assert!(sound.iter().all(|s| *s > 0.0), "no sample silenced");
    assert!(heard[start + 300..].iter().all(|s| *s == 0.0));
    let largest_step = sound
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f32, f32::max);
    assert!(largest_step <= 0.5 / 150.0 + 1e-6, "step of {largest_step}");
    assert!(sound[299] < 0.5 / 200.0, "ends near silence");
}

/// A lone sample is heard, not zeroed by its own fades.
#[test]
fn a_single_sample_is_heard() {
    let mut buffer = nominal();
    buffer.push(&[0.5]);
    let mut heard = Vec::new();
    for _ in 0..40 {
        heard.extend_from_slice(&tick(&mut buffer));
    }
    assert_eq!(heard.iter().filter(|s| **s != 0.0).count(), 1);
}
