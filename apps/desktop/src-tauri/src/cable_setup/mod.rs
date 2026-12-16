//! Installation of VB-Cable, the virtual cable made by VB-Audio: its own
//! package, unmodified, shipped next to Anyvox by the builds that include
//! it. Used by the interface, and by Anyvox's installer through [`cli`].
//!
//! Anyvox never gets administrator rights: only VB-Audio's setup program
//! asks Windows for them, once its package is checked (`package`) and
//! unpacked where nothing can change it meanwhile (`unpacked`).

mod access;
pub mod cli;
mod elevated;
mod error;
mod locked_folder;
mod package;
mod presence;
mod service;
mod unpacked;
#[cfg(test)]
mod without_admin;

pub use error::CableError;
pub use service::{CableSetup, Presence, System};

/// Window that owns Windows' permission request, as a raw handle: without
/// one, the request may stay in the taskbar.
pub type Owner = Option<isize>;

/// The set-up of the running program, on the real Windows.
pub fn installed() -> CableSetup {
    let package = std::env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(package::path_in));
    CableSetup::new(package, Box::new(service::Windows))
}
