//! Whether a voice is high or deep, from the mean of its prints and its
//! pitch: a small network (`data/voice-register.json`), learnt once from
//! recordings of readers whose sex is known. Its numbers mean something for
//! one print model only.

use std::sync::LazyLock;

use serde::Deserialize;

/// Numbers of a print, from the model of `data/separation.json`.
const PRINT_VALUES: usize = 192;

/// What one hidden unit takes in: the print, then the pitch.
const INPUTS: usize = PRINT_VALUES + 1;

#[derive(Debug, Deserialize)]
struct Network {
    hidden: usize,
    /// Weights of each hidden unit in turn, their biases, the weights of
    /// the output, its bias.
    numbers: Vec<f32>,
}

static NETWORK: LazyLock<Network> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../data/voice-register.json"))
        .expect("data/voice-register.json is checked by the tests")
});

/// Reads the network now, rather than during the first words of a call.
pub fn prepare() {
    LazyLock::force(&NETWORK);
}

/// How high the voice of mean print `mean` is, `octaves` being its pitch: see
/// [`HowHigh`](anyvox_core::ports::voice_print::HowHigh).
pub fn how_high(mean: &[f32], octaves: f32) -> f32 {
    let hidden = NETWORK.hidden;
    let (weights, rest) = NETWORK.numbers.split_at(hidden * INPUTS);
    let (biases, output) = rest.split_at(hidden);
    let units = weights.as_chunks::<INPUTS>().0.iter().zip(biases);
    let sum: f32 = units
        .zip(output)
        .map(|((weights, bias), out)| {
            let print: f32 = weights.iter().zip(mean).map(|(w, v)| w * v).sum();
            out * (print + weights[PRINT_VALUES] * octaves + bias).tanh()
        })
        .sum();
    sum + output[hidden]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Origin {
        model_sha256: String,
        source: String,
        licence: String,
    }

    #[test]
    fn the_network_is_the_one_of_the_print_model() {
        let text = include_str!("../../../../data/voice-register.json");
        let origin: Origin = serde_json::from_str(text).unwrap();
        let files = crate::files::SeparationFiles::new("");
        assert_eq!(origin.model_sha256, files.pinned()[1].sha256);
        assert!(!origin.source.is_empty() && !origin.licence.is_empty());
        let hidden = NETWORK.hidden;
        assert_eq!(NETWORK.numbers.len(), hidden * INPUTS + 2 * hidden + 1);
        assert!(NETWORK.numbers.iter().all(|number| number.is_finite()));
    }

    /// Expected values worked out from the same file, apart from this code.
    #[test]
    fn the_print_counts_as_it_was_learnt() {
        let values: Vec<f32> = (0..PRINT_VALUES)
            .map(|i| ((i * 37) % 11) as f32 - 5.0)
            .collect();
        let norm = values.iter().map(|v| v * v).sum::<f32>().sqrt();
        let print: Vec<f32> = values.iter().map(|v| v / norm).collect();
        let opposite: Vec<f32> = print.iter().map(|v| -v).collect();
        assert!((how_high(&print, 0.1) + 0.563_7).abs() < 0.001);
        assert!((how_high(&opposite, 0.1) + 0.061_3).abs() < 0.001);
    }

    #[test]
    fn a_higher_pitch_makes_a_voice_higher() {
        // A print halfway between everyone's: only the pitch tells.
        let nobody = vec![0.0; PRINT_VALUES];
        assert!(how_high(&nobody, 0.5) > how_high(&nobody, -0.5) + 0.5);
    }
}
