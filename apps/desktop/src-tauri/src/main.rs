// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyvox_desktop::cable_setup;

fn main() {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned());
    if let Some(code) = cable_setup::cli::answer(args, cable_setup::installed) {
        std::process::exit(code);
    }
    anyvox_desktop::run();
}
