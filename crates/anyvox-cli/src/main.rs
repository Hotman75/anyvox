//! Headless engine and test tools.
//!
//! `anyvox-cli run` drives the real outbound engine from a WAV file through
//! a local fake Gemini server into a file or the virtual cable, and can
//! write its measurements for `scripts/e2e-vm.ps1`; see
//! [`args::USAGE`] for the commands. The real Gemini service is never
//! contacted.

mod analysis;
mod args;
mod cable_recorder;
mod catalog;
mod cmd;
mod console;
mod file_audio;
mod metrics_json;
mod replay_gate;
mod report;
mod sentences;
mod service;
mod timeline;

use std::process::ExitCode;

use args::Command;

fn main() -> ExitCode {
    let command = match args::parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(error) => {
            console::err(format_args!("{error}\n\n{}", args::USAGE));
            return ExitCode::from(2);
        }
    };
    let result = match command {
        Command::Help => {
            console::out(format_args!("{}", args::USAGE));
            Ok(())
        }
        Command::Devices => cmd::devices::run(),
        Command::Apps => cmd::apps::run(),
        Command::CaptureApp(capture) => cmd::capture_app::run(&capture),
        Command::Run(run) => cmd::run::run(&run),
        Command::Speech(speech) => cmd::speech::run(&speech),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            console::err(format_args!("error: {error}"));
            ExitCode::FAILURE
        }
    }
}
