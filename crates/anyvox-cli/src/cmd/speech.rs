//! `speech`: writes a test file of synthetic speech-like sentences (never a
//! real voice), for end-to-end runs.

use std::time::Duration;

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_testkit::signals;
use anyvox_testkit::wav::write_wav;

use crate::args::SpeechArgs;
use crate::cmd::CommandError;
use crate::console;

/// Silence before the first sentence.
const LEAD: Duration = Duration::from_secs(1);

/// The samples of the test file: silence, then each sentence followed by
/// the gap.
pub fn samples(args: &SpeechArgs) -> Vec<f32> {
    let mut out = signals::silence(INTERNAL_SAMPLE_RATE, LEAD);
    for (index, &length) in args.sentences.iter().enumerate() {
        let seed = sentence_seed(args.seed, index);
        out.extend(signals::speech_like(INTERNAL_SAMPLE_RATE, length, seed));
        out.extend(signals::silence(INTERNAL_SAMPLE_RATE, args.gap));
    }
    out
}

/// Seed of one sentence: `seed` and `index` mixed (splitmix64), so no two
/// sentences of two files repeat each other (`seed + index` would give the
/// same sentence to file 1 sentence 2 and file 2 sentence 1). The result is
/// odd, as the generator forces its lowest bit to one: two seeds that differ
/// only by that bit would give the same syllables.
fn sentence_seed(seed: u64, index: usize) -> u64 {
    let mut z = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(index as u64)
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z << 1) | 1
}

/// Writes the test file.
pub fn run(args: &SpeechArgs) -> Result<(), CommandError> {
    let samples = samples(args);
    write_wav(&args.output, INTERNAL_SAMPLE_RATE, &samples)?;
    console::out(format_args!(
        "wrote {} sentences, {:.2} s",
        args.sentences.len(),
        samples.len() as f64 / f64::from(INTERNAL_SAMPLE_RATE)
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use anyvox_testkit::segments::{SegmentRules, sound_segments};

    use super::*;

    #[test]
    fn every_sentence_of_every_file_has_its_own_seed() {
        let mut seeds: Vec<u64> = (1..=20)
            .flat_map(|seed| (0..5).map(move |index| sentence_seed(seed, index)))
            .collect();
        assert!(seeds.iter().all(|seed| seed & 1 == 1));
        let count = seeds.len();
        seeds.sort_unstable();
        seeds.dedup();
        assert_eq!(seeds.len(), count);
        assert_eq!(sentence_seed(1, 0), sentence_seed(1, 0));
    }

    #[test]
    fn sentences_are_found_back_one_by_one() {
        let args = SpeechArgs {
            output: PathBuf::from("unused.wav"),
            sentences: vec![Duration::from_millis(600), Duration::from_secs(2)],
            gap: Duration::from_secs(1),
            seed: 3,
        };
        let samples = samples(&args);
        let rate = INTERNAL_SAMPLE_RATE as usize;
        assert_eq!(samples.len(), rate * (1 + 1) + rate * 6 / 10 + rate * 3);
        let segments = sound_segments(&samples, &SegmentRules::speech(INTERNAL_SAMPLE_RATE));
        assert_eq!(segments.len(), 2, "{segments:?}");
        assert!(segments[0].start >= rate && segments[0].end <= rate * 16 / 10);
    }
}
