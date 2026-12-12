//! Headless engine and test tools.
//!
//! `anyvox-cli run` drives the real outbound engine from a WAV file through
//! a local fake Gemini server into a file or the virtual cable; see
//! [`args::USAGE`] for the commands. The real Gemini service is never
//! contacted.

mod args;
mod cable_recorder;
mod catalog;
mod cmd;
mod console;
mod file_audio;
mod replay_gate;
mod report;
mod service;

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
        Command::Run(run) => cmd::run::run(&run),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            console::err(format_args!("error: {error}"));
            ExitCode::FAILURE
        }
    }
}
