//! Applications that play audio: listing them grouped by executable,
//! finding the process to capture, probing support, change notifications.

mod browsers;
mod catalog;
mod grouping;
mod identity;
mod process;
mod process_tree;
mod resolve;
mod session_watch;
mod sessions;
mod support;

pub use catalog::WasapiAppCatalog;

pub(crate) use identity::{app_id_from_path, path_from_session_identifier, same_file_name};
pub(crate) use process::ProcessHandle;
pub(crate) use resolve::find_target;
