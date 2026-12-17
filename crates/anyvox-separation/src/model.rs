//! The model itself: one window of sound in, two voices out.

use std::fmt;

use ort::session::Session;
use ort::value::Tensor;

use crate::files::{FileError, SeparationFiles};
use crate::runtime;
use crate::stitch::WINDOW;

/// Threads of the computation: two keep up without starving the call.
const THREADS: usize = 2;

/// The model does not work; the stage that failed is in the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelError;

/// Tells two voices apart in one window.
pub trait TwoVoices {
    /// The two voices of `heard` ([`WINDOW`] samples at 16 kHz), as long as
    /// it, at any level and in any order.
    fn separate(&mut self, heard: &[f32]) -> Result<[Vec<f32>; 2], ModelError>;
}

/// The ONNX model.
pub struct OnnxModel {
    session: Session,
}

impl fmt::Debug for OnnxModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OnnxModel").finish_non_exhaustive()
    }
}

impl OnnxModel {
    /// Checks and loads the runtime and the model. Takes a moment.
    pub fn load(files: &SeparationFiles) -> Result<Self, ModelError> {
        let environment = runtime::environment(files)?;
        let model = files.model().map_err(|error| refused("model", error))?;
        let mut loaded = Session::builder(&environment)
            .and_then(|b| Ok(b.with_intra_threads(THREADS)?))
            // Threads waiting for work must not burn the processor.
            .and_then(|b| Ok(b.with_intra_op_spinning(false)?))
            .and_then(|mut b| b.commit_from_memory(model.bytes()))
            .map(|session| Self { session })
            .map_err(|_| failed("model"))?;
        // The first run is slower: not during the call.
        loaded.separate(&vec![0.0; WINDOW])?;
        Ok(loaded)
    }

    fn run(&mut self, heard: &[f32]) -> ort::Result<Vec<f32>> {
        let input = Tensor::from_array(([1, heard.len()], heard.to_vec()))?;
        let outputs = self.session.run(ort::inputs!["x" => input])?;
        let (_, voices) = outputs[0].try_extract_tensor::<f32>()?;
        Ok(voices.to_vec())
    }
}

impl TwoVoices for OnnxModel {
    fn separate(&mut self, heard: &[f32]) -> Result<[Vec<f32>; 2], ModelError> {
        let mut first = self.run(heard).map_err(|_| failed("run"))?;
        if first.len() != 2 * heard.len() || first.iter().any(|s| !s.is_finite()) {
            return Err(failed("output"));
        }
        let second = first.split_off(heard.len());
        Ok([first, second])
    }
}

pub(crate) fn refused(what: &str, error: FileError) -> ModelError {
    log::warn!("separation: {what} refused ({error:?})");
    ModelError
}

/// The runtime's own message may hold a path: only the stage is logged.
pub(crate) fn failed(stage: &str) -> ModelError {
    log::warn!("separation: {stage} failed");
    ModelError
}
