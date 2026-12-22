//! Headless engine and test tools.
//!
//! `anyvox-cli run` drives the real outbound engine from a WAV file through
//! a local fake Gemini server into a file or the virtual cable, and can
//! write its measurements for `scripts/e2e-vm.ps1`; `anyvox-cli two-way`
//! drives both directions from two WAV files (or a WAV file and a real
//! application) into two files; `anyvox-cli listen` drives the "listen"
//! mode on a real application and checks its volume is set back;
//! `anyvox-cli speak` drives the "speak" mode to the cable, a device or a
//! WAV file; `anyvox-cli word-loss` compares a reference text with a
//! transcription; `anyvox-cli check-model` asks the real service whether it
//! accepts a model name; see [`args::USAGE`] for the commands. The real
//! Gemini service is contacted only by `check-model` and with `--free-key`.

mod analysis;
mod app_lookup;
mod app_tee;
mod args;
mod backlog_probe;
mod cable_recorder;
mod catalog;
mod cmd;
mod console;
mod cross_talk;
mod file_audio;
mod level_probe;
mod listen_levels;
mod listen_loudness;
mod listen_metrics;
mod metrics_json;
mod real_service;
mod replay_gate;
mod report;
mod run_service;
mod sentences;
mod service;
mod speak_save;
mod speak_stop;
mod timeline;
mod two_way_catalog;
mod two_way_measure;
mod two_way_metrics;
mod volume_journal;
mod word_loss;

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
    anyvox_audio_win::keep_process_responsive();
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
        Command::TwoWay(two_way) => cmd::two_way::run(&two_way),
        Command::Speak(speak) => cmd::speak::run(&speak),
        Command::Listen(listen) => cmd::listen::run(&listen),
        Command::RestoreVolumes(dir) => cmd::restore_volumes::run(&dir),
        Command::WordLoss(args) => cmd::word_loss::run(&args),
        Command::CheckModel(args) => cmd::check_model::run(&args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            console::err(format_args!("error: {error}"));
            ExitCode::FAILURE
        }
    }
}
