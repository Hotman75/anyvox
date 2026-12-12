//! Speech gate, pre-roll and held audio of the uplink.

use super::*;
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
