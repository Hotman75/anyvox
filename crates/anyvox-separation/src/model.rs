//! Why a model gives nothing, and what the log says of it.

use crate::files::FileError;

/// The model does not work; the stage that failed is in the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelError;

pub(crate) fn refused(what: &str, error: FileError) -> ModelError {
    log::warn!("separation: {what} refused ({error:?})");
    ModelError
}

/// The runtime's own message may hold a path: only the stage is logged.
pub(crate) fn failed(stage: &str) -> ModelError {
    log::warn!("separation: {stage} failed");
    ModelError
}
