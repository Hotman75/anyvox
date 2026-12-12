//! J1-6: the outbound hot path (capture block → uplink → session, translation
//! → playback, routing) never allocates once built.
//!
//! The test installs a counting global allocator; it is the only test in
//! this binary so the count is not disturbed by other tests.

// The allocator below only forwards to the system allocator.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Duration;

use anyvox_core::api::snapshot::OutputRoute;
use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::convert::f32_to_pcm16;
use anyvox_core::audio::format::{BLOCK_SAMPLES, DOWNLINK_SAMPLE_RATE, INTERNAL_SAMPLE_RATE};
use anyvox_core::pipeline::outbound::{Outbound, OutboundConfig};
use anyvox_core::pipeline::uplink::UplinkRoute;
use anyvox_core::ports::translation::{SendError, SessionTx};
use anyvox_core::vad::energy::EnergyVad;
use anyvox_testkit::signals;

thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

struct CountingAllocator;

fn record() {
    // `try_with` so allocations during thread teardown are not a problem.
    let _ = TRACKING.try_with(|tracking| {
        if tracking.get() {
            let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        }
    });
}

// SAFETY: every call is forwarded unchanged to the system allocator.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record();
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record();
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record();
        // SAFETY: same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Counts allocations made by `f` on this thread.
fn allocations_in(f: impl FnOnce()) -> usize {
    ALLOCATIONS.with(|count| count.set(0));
    TRACKING.with(|tracking| tracking.set(true));
    f();
    TRACKING.with(|tracking| tracking.set(false));
    ALLOCATIONS.with(Cell::get)
}

/// Session that accepts everything and keeps nothing.
#[derive(Debug, Default)]
struct NullTx {
    chunks: usize,
}

impl SessionTx for NullTx {
    fn send_audio(&mut self, _pcm: &[i16]) -> Result<(), SendError> {
        self.chunks += 1;
        Ok(())
    }

    fn end_audio_stream(&mut self) -> Result<(), SendError> {
        Ok(())
    }

    fn close(&mut self) {}
}

#[test]
fn outbound_hot_path_does_not_allocate() {
    let mic = signals::concat(&[
        &signals::silence(INTERNAL_SAMPLE_RATE, Duration::from_secs(1)),
        &signals::speech_like(INTERNAL_SAMPLE_RATE, Duration::from_secs(3), 31),
        &signals::silence(INTERNAL_SAMPLE_RATE, Duration::from_secs(3)),
    ]);
    let tone = signals::sine(DOWNLINK_SAMPLE_RATE, 500.0, 0.5, Duration::from_millis(100));
    let mut translation = vec![0_i16; tone.len()];
    f32_to_pcm16(&tone, &mut translation);
    let zeros = vec![0_i16; translation.len()];
    let blocks: Vec<AudioBlock> = mic
        .as_chunks::<BLOCK_SAMPLES>()
        .0
        .iter()
        .map(|part| AudioBlock::from_array(*part))
        .collect();

    let mut outbound = Outbound::new(Box::new(EnergyVad::default()), OutboundConfig::default());
    let mut tx = NullTx::default();
    let mut out = AudioBlock::silence();

    let allocations = allocations_in(|| {
        for (index, block) in blocks.iter().enumerate() {
            let route = match index {
                0..150 => UplinkRoute::Hold,
                _ => UplinkRoute::Send,
            };
            if index % 10 == 0 {
                outbound.push_translation(&translation);
                outbound.push_translation(&zeros);
            }
            match index {
                200 => outbound.set_output(OutputRoute::Translation),
                400 => outbound.purge_translation(),
                450 => outbound.set_output(OutputRoute::Silence),
                500 => outbound.set_output(OutputRoute::Original),
                _ => {}
            }
            outbound.process(block, route, Some(&mut tx), &mut out);
        }
        outbound.uplink_mut().reset();
    });
    assert_eq!(allocations, 0, "the hot path allocated");
    assert!(tx.chunks > 0, "speech was sent");
}
