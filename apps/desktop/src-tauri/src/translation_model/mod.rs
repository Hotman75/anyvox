//! Name of the translation model: shipped file, cache of the last download,
//! and the latest published version, looked up while the application runs.
//! Google renames its models: publishing the new name is enough for every
//! running copy to use it.

pub mod embedded;
pub mod service;

pub use service::TranslationModelService;
