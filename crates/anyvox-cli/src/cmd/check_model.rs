//! `check-model`: opens one session on the real service with the free key,
//! sends nothing, and tells whether the service accepts the model. To try a
//! new model name before publishing it in `data/model.json`.

use std::thread;
use std::time::{Duration, Instant};

use anyvox_core::config::languages::LanguageCode;
use anyvox_core::config::voices::VoiceChoice;
use anyvox_core::ports::translation::{SessionConfig, SessionEvent};

use crate::args::CheckModelArgs;
use crate::cmd::CommandError;
use crate::console;
use crate::real_service::RealService;

/// Longest wait for the service's answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
/// Wait between two looks at the session.
const STEP: Duration = Duration::from_millis(20);

/// Runs the check. Fails if the service refuses the model.
pub fn run(args: &CheckModelArgs) -> Result<(), CommandError> {
    let service = RealService::start_with_model(args.model.as_deref())?;
    let config = SessionConfig {
        target_language: LanguageCode::new("en").ok_or("language refused")?,
        voice: VoiceChoice::default(),
    };
    let mut session = service.connector().open(&config);
    let started = Instant::now();
    while started.elapsed() < ANSWER_TIMEOUT {
        match session.rx.try_recv() {
            Some(SessionEvent::Ready) => {
                session.tx.close();
                console::out(format_args!(
                    "accepted in {} ms",
                    started.elapsed().as_millis()
                ));
                return Ok(());
            }
            Some(SessionEvent::Closed(reason)) => {
                return Err(format!("session refused: {reason:?}").into());
            }
            Some(_) => {}
            None => thread::sleep(STEP),
        }
    }
    Err("no answer from the service".into())
}
