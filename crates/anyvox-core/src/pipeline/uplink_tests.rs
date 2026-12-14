//! Speech gate, pre-roll and held audio of the uplink.

use super::*;
use crate::ports::translation::SendError;
use crate::vad::energy::EnergyVad;

fn loud() -> AudioBlock {
    AudioBlock::from_array(std::array::from_fn(|i| 0.3 * (i as f32 * 0.13).sin()))
}

#[test]
fn block_maps_to_160_uplink_samples() {
    assert_eq!(BLOCK_UPLINK_SAMPLES, 160);
}

#[test]
fn silence_queues_nothing_and_speech_queues_pre_roll() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    for _ in 0..100 {
        let report = uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
        assert_eq!(report, UplinkReport::default());
    }
    assert_eq!(uplink.queued_chunks(), 0);
    let mut started = false;
    for _ in 0..3 {
        let report = uplink.process(&loud(), UplinkRoute::Hold, None);
        started |= report.speech == Some(SpeechChange::Started);
    }
    assert!(started);
    // 800 ms of pre-roll = 8 chunks, plus what followed.
    assert!(uplink.queued_chunks() >= 8);
}

#[test]
fn discard_drops_held_audio() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    for _ in 0..60 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
    }
    for _ in 0..20 {
        uplink.process(&loud(), UplinkRoute::Hold, None);
    }
    assert!(uplink.queued_chunks() > 0);
    uplink.process(&loud(), UplinkRoute::Discard, None);
    assert_eq!(uplink.queued_chunks(), 0);
}

/// Speech, then `blocks` of silence, all on `route`, with the tail kept
/// open or not; returns the reports of the silent blocks.
fn speak_then_wait(
    uplink: &mut Uplink,
    tx: &mut dyn SessionTx,
    blocks: usize,
    open: bool,
) -> Vec<UplinkReport> {
    for _ in 0..60 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Discard, None);
    }
    let mut started = false;
    for _ in 0..50 {
        uplink.keep_tail_open(open);
        let report = uplink.process(&loud(), UplinkRoute::Send, Some(&mut *tx));
        started |= report.speech == Some(SpeechChange::Started);
    }
    assert!(started);
    (0..blocks)
        .map(|_| {
            uplink.keep_tail_open(open);
            uplink.process(&AudioBlock::silence(), UplinkRoute::Send, Some(&mut *tx))
        })
        .collect()
}

/// Counts chunks sent.
#[derive(Default)]
struct Counter {
    chunks: usize,
}

impl SessionTx for Counter {
    fn send_audio(&mut self, _chunk: &[i16]) -> Result<(), SendError> {
        self.chunks += 1;
        Ok(())
    }

    fn end_audio_stream(&mut self) -> Result<(), SendError> {
        Ok(())
    }

    fn close(&mut self) {}
}

#[test]
fn an_open_tail_keeps_sending_past_its_length_then_closes() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    let mut tx = Counter::default();
    // 2 s of tail plus the detector's release, then 3 s more.
    let reports = speak_then_wait(&mut uplink, &mut tx, 550, true);
    assert!(reports.iter().all(|r| !r.tail_ended), "kept open");
    assert!(uplink.is_sending());
    let sent = tx.chunks;
    assert!(sent >= 50, "speech and silence sent ({sent} chunks)");
    let late: usize = reports[400..].iter().map(|r| r.sent_chunks).sum();
    assert!(late >= 14, "silence still sent past 4 s ({late} chunks)");

    uplink.keep_tail_open(false);
    let report = uplink.process(&AudioBlock::silence(), UplinkRoute::Send, Some(&mut tx));
    assert!(report.tail_ended, "closing ends the tail");
    assert!(!uplink.is_sending());
    let after = tx.chunks;
    for _ in 0..100 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Send, Some(&mut tx));
    }
    assert_eq!(tx.chunks, after, "nothing sent once closed");
}

#[test]
fn a_closed_tail_ends_after_its_length() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    let mut tx = Counter::default();
    let reports = speak_then_wait(&mut uplink, &mut tx, 550, false);
    let ended = reports
        .iter()
        .position(|r| r.tail_ended)
        .expect("tail ended");
    // 2 s of tail after the detector's release (about 600 ms).
    assert!(
        (240..=270).contains(&ended),
        "tail ended after {ended} blocks"
    );
    assert!(!uplink.is_sending());
}

/// Held audio sent after the tail ran out (session ready late): opening
/// the tail again sends silence after it, never the stale pre-roll.
#[test]
fn reopening_after_the_tail_sends_silence_not_the_pre_roll() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    for _ in 0..30 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
    }
    for _ in 0..50 {
        uplink.process(&loud(), UplinkRoute::Hold, None);
    }
    for _ in 0..300 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
    }
    assert!(!uplink.is_sending());
    let held = uplink.queued_chunks();
    uplink.keep_tail_open(true);
    for _ in 0..100 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
    }
    // One second more of live silence.
    assert_eq!(uplink.queued_chunks(), held + 10);
    // Speech resuming then adds no stale pre-roll (8 chunks).
    let mut started = false;
    for _ in 0..5 {
        let report = uplink.process(&loud(), UplinkRoute::Hold, None);
        started |= report.speech == Some(SpeechChange::Started);
    }
    assert!(started);
    assert!(uplink.queued_chunks() <= held + 11);
}

/// Continuous gating: every captured block reaches the session, speech or
/// not, without the tail ever ending; the speech gate sends nothing.
#[test]
fn continuous_gating_sends_every_block() {
    let mut speech_gated = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    let mut continuous = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    continuous.set_gating(SendGating::Continuous);
    let (mut gated_tx, mut continuous_tx) = (Counter::default(), Counter::default());
    let mut ended = false;
    // 10 s of silence with a second of speech in the middle.
    for index in 0..1_000 {
        let block = if (400..500).contains(&index) {
            loud()
        } else {
            AudioBlock::silence()
        };
        speech_gated.process(&block, UplinkRoute::Send, Some(&mut gated_tx));
        let report = continuous.process(&block, UplinkRoute::Send, Some(&mut continuous_tx));
        ended |= report.tail_ended;
    }
    assert!(!ended, "the continuous stream has no tail to end");
    // 1,000 blocks of 160 samples: 100 chunks, the first block with them.
    assert_eq!(continuous_tx.chunks, 100, "every block sent");
    assert!(
        gated_tx.chunks < 50,
        "the speech gate sent {} chunks",
        gated_tx.chunks
    );
}

/// Continuous gating while the route discards: nothing is queued, and the
/// pre-roll is kept for the next speech, as with the speech gate.
#[test]
fn continuous_gating_feeds_the_pre_roll_while_discarded() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    uplink.set_gating(SendGating::Continuous);
    for _ in 0..200 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Discard, None);
    }
    assert_eq!(uplink.queued_chunks(), 0);
    assert!(!uplink.is_sending());
    // Held from the next block: the pre-roll goes first, then every block.
    uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
    for _ in 0..100 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
    }
    assert!(uplink.is_sending());
    assert!(uplink.queued_chunks() >= 18, "pre-roll and a second held");
}

/// A burst factor of 1 sends held audio at real time: after the first
/// allowance (pre-roll and a chunk), one chunk per 100 ms.
#[test]
fn burst_factor_one_is_real_time() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    uplink.set_burst_factor(1);
    uplink.set_gating(SendGating::Continuous);
    for _ in 0..300 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
    }
    let held = uplink.queued_chunks();
    assert!(held >= 30, "{held} chunks held");
    let mut tx = Counter::default();
    uplink.process(&AudioBlock::silence(), UplinkRoute::Send, Some(&mut tx));
    let first = tx.chunks;
    assert_eq!(first, 9, "first allowance: 800 ms of pre-roll and a chunk");
    for _ in 0..100 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Send, Some(&mut tx));
    }
    assert_eq!(tx.chunks - first, 10, "one chunk per 100 ms");
    assert!(uplink.queued_chunks() > 0, "the backlog is still there");
}

/// Continuous gating, the route turning to a discard: the block analysed
/// just before the discard was known is not lost but kept in the
/// pre-roll, which then holds every block since, none missing.
#[test]
fn a_discard_keeps_the_block_it_was_decided_for() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    uplink.set_gating(SendGating::Continuous);
    let mut tx = Counter::default();
    for _ in 0..100 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Send, Some(&mut tx));
    }
    assert!(uplink.pre_roll.is_empty());
    // This block passed the gate (the route was still a send when it was
    // analysed), then the route discards.
    uplink.process(&AudioBlock::silence(), UplinkRoute::Discard, None);
    assert_eq!(uplink.pre_roll.len(), BLOCK_UPLINK_SAMPLES);
    for _ in 0..4 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Discard, None);
    }
    assert_eq!(uplink.pre_roll.len(), 5 * BLOCK_UPLINK_SAMPLES);
}

/// A discard gives the pre-roll the partial chunk not yet queued, not only
/// the last block: the audio just before the next speech is whole.
#[test]
fn a_discard_gives_back_the_partial_chunk() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    uplink.set_gating(SendGating::Continuous);
    let mut tx = Counter::default();
    // 100 blocks make 10 whole chunks; 4 more wait in the chunker.
    for _ in 0..104 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Send, Some(&mut tx));
    }
    assert!(uplink.pre_roll.is_empty());
    uplink.process(&AudioBlock::silence(), UplinkRoute::Discard, None);
    assert_eq!(uplink.pre_roll.len(), 5 * BLOCK_UPLINK_SAMPLES);
}

/// A block held, not discarded, is not given back to the pre-roll by a
/// discard decided later for another block.
#[test]
fn a_held_block_is_not_given_back_later() {
    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    uplink.set_gating(SendGating::Continuous);
    let mut tx = Counter::default();
    for _ in 0..100 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Send, Some(&mut tx));
    }
    uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
    assert!(uplink.last_passed.is_none());
}
