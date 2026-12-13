//! Declares the application's own commands, so each window is granted only
//! those it needs (see `capabilities/`).
//!
//! The list lives in `src/command_names.rs`, shared with the library (and
//! the capability test) so it is written once. Commands granted to no
//! window yet (`toggle_translation`, `set_voice`, `set_monthly_cap`…) are
//! reserved for milestones 2 and 3: see the list's documentation.

include!("src/command_names.rs");

fn main() {
    println!("cargo:rerun-if-changed=src/command_names.rs");
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to run the Tauri build script");
}
