//! Peaks of the audio sent, traced at the time it was captured.

use super::*;
use crate::ports::translation::SendError;
use crate::vad::energy::EnergyVad;

fn loud() -> AudioBlock {
    AudioBlock::from_array(std::array::from_fn(|i| 0.3 * (i as f32 * 0.13).sin()))
}

/// A session taking every chunk.
struct Accept;

impl SessionTx for Accept {
    fn send_audio(&mut self, _chunk: &[i16]) -> Result<(), SendError> {
        Ok(())
    }

    fn end_audio_stream(&mut self) -> Result<(), SendError> {
        Ok(())
    }

    fn close(&mut self) {}
}

fn uplink() -> Uplink {
    Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default())
}

fn take(uplink: &mut Uplink, into: &mut Vec<(u64, f32)>) {
    uplink.take_sent(|ordinal, peak| into.push((ordinal, peak)));
}

#[test]
fn nothing_is_traced_when_nothing_is_sent() {
    let mut uplink = uplink();
    let mut sent = Vec::new();
    for _ in 0..50 {
        uplink.process(&loud(), UplinkRoute::Discard, None);
        take(&mut uplink, &mut sent);
    }
    for _ in 0..50 {
        uplink.process(&loud(), UplinkRoute::Hold, None);
        take(&mut uplink, &mut sent);
    }
    assert!(sent.is_empty());
    assert_eq!(uplink.analysed_blocks(), 100);
}

#[test]
fn held_audio_is_traced_where_it_was_captured() {
    let mut uplink = uplink();
    let mut sent = Vec::new();
    for _ in 0..60 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Hold, None);
    }
    for _ in 0..20 {
        uplink.process(&loud(), UplinkRoute::Hold, None);
        take(&mut uplink, &mut sent);
    }
    assert!(sent.is_empty(), "held, not sent");
    let mut tx = Accept;
    for _ in 0..100 {
        uplink.process(&loud(), UplinkRoute::Send, Some(&mut tx));
        take(&mut uplink, &mut sent);
    }
    // The pre-roll (all 60 silent blocks) first, then every block after
    // it, each once and in order.
    let ordinals: Vec<u64> = sent.iter().map(|(ordinal, _)| *ordinal).collect();
    assert_eq!(ordinals[0], 0);
    assert!(
        ordinals.windows(2).all(|w| w[1] == w[0] + 1),
        "{ordinals:?}"
    );
    assert!(ordinals.len() > 100);
    for (ordinal, peak) in &sent {
        if *ordinal < 60 {
            assert_eq!(*peak, 0.0, "block {ordinal}");
        } else if *ordinal > 62 {
            // Past the resampler's onset.
            assert!(*peak > 0.2, "block {ordinal}: {peak}");
        }
    }
}

#[test]
fn tracing_stops_with_the_tail() {
    let mut uplink = uplink();
    let mut tx = Accept;
    let mut sent = Vec::new();
    // The detector learns the background first.
    for _ in 0..60 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Discard, None);
    }
    for _ in 0..30 {
        uplink.process(&loud(), UplinkRoute::Send, Some(&mut tx));
        take(&mut uplink, &mut sent);
    }
    // Silence until the tail closes and every chunk is out.
    for _ in 0..400 {
        uplink.process(&AudioBlock::silence(), UplinkRoute::Send, Some(&mut tx));
        take(&mut uplink, &mut sent);
    }
    // The tail closed long before the end: nothing after it is traced.
    let last = sent
        .last()
        .map(|(ordinal, _)| *ordinal)
        .expect("speech sent");
    assert!(last + 100 < uplink.analysed_blocks(), "last {last}");
    let ordinals: Vec<u64> = sent.iter().map(|(ordinal, _)| *ordinal).collect();
    assert!(ordinals.windows(2).all(|w| w[1] == w[0] + 1));
}
