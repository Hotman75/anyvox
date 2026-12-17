//! ONNX Runtime, loaded once: a process can only have one environment, kept
//! for every model opened later.

use std::sync::{Mutex, PoisonError};

use ort::environment::Environment;

use crate::files::SeparationFiles;
use crate::model::{ModelError, failed, refused};

/// The environment, once the runtime is loaded.
static LOADED: Mutex<Option<Environment>> = Mutex::new(None);

/// The environment; the first call checks and loads the runtime. After a
/// failure the next call tries again.
pub(crate) fn environment(files: &SeparationFiles) -> Result<Environment, ModelError> {
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(environment) = loaded.as_ref() {
        return Ok(environment.clone());
    }
    let runtime = files.runtime().map_err(|error| refused("runtime", error))?;
    let environment = ort::init_from(runtime.path())
        .map_err(|_| failed("runtime"))?
        .with_telemetry(false)
        .build()
        .map_err(|_| failed("environment"))?;
    Ok(loaded.insert(environment).clone())
}
