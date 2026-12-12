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
    // 500 ms of pre-roll = 5 chunks, plus what followed.
    assert!(uplink.queued_chunks() >= 5);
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
    // 2 s of tail after the detector's release (about 200 ms).
    assert!(
        (200..=230).contains(&ended),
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
    // Speech resuming then adds no stale pre-roll (5 chunks).
    let mut started = false;
    for _ in 0..5 {
        let report = uplink.process(&loud(), UplinkRoute::Hold, None);
        started |= report.speech == Some(SpeechChange::Started);
    }
    assert!(started);
    assert!(uplink.queued_chunks() <= held + 11);
}
