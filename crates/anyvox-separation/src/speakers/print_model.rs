//! The model itself: one window of spectrum in, the print of its voice out.

use std::fmt;

use ort::session::Session;
use ort::value::Tensor;

use crate::files::SeparationFiles;
use crate::model::{ModelError, failed, refused};
use crate::runtime;
use crate::speakers::fbank::{BANDS, Frame};

/// Frames of a window (1.5 s).
pub const FRAMES: usize = 148;

/// Recognises the voice of one window.
pub trait PrintModel {
    /// Print of `window` ([`FRAMES`] frames), of any length.
    fn print(&mut self, window: &[Frame]) -> Result<Vec<f32>, ModelError>;
}

/// The ONNX model.
pub struct OnnxPrintModel {
    session: Session,
}

impl fmt::Debug for OnnxPrintModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OnnxPrintModel").finish_non_exhaustive()
    }
}

impl OnnxPrintModel {
    /// Checks and loads the runtime and the model. Takes a moment.
    pub fn load(files: &SeparationFiles) -> Result<Self, ModelError> {
        let environment = runtime::environment(files)?;
        let model = files.model().map_err(|error| refused("prints", error))?;
        let mut loaded = Session::builder(&environment)
            .and_then(|b| Ok(b.with_intra_threads(1)?))
            .and_then(|b| Ok(b.with_intra_op_spinning(false)?))
            .and_then(|mut b| b.commit_from_memory(model.bytes()))
            .map(|session| Self { session })
            .map_err(|_| failed("prints"))?;
        // The first run is slower: not during the call.
        loaded.print(&[[0.0; BANDS]; FRAMES])?;
        Ok(loaded)
    }

    fn run(&mut self, window: &[Frame]) -> ort::Result<Vec<f32>> {
        let input = Tensor::from_array(([1, window.len(), BANDS], window.concat()))?;
        let outputs = self.session.run(ort::inputs![input])?;
        let (_, print) = outputs[0].try_extract_tensor::<f32>()?;
        Ok(print.to_vec())
    }
}

impl PrintModel for OnnxPrintModel {
    fn print(&mut self, window: &[Frame]) -> Result<Vec<f32>, ModelError> {
        let print = self.run(window).map_err(|_| failed("prints run"))?;
        if print.is_empty() || print.iter().any(|value| !value.is_finite()) {
            return Err(failed("prints output"));
        }
        Ok(print)
    }
}
