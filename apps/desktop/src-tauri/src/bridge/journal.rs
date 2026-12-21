//! What the bridge writes to the log: states, codes and flags only. Never
//! audio, translated text, settings values or the API key.

use anyvox_core::api::event::EngineEvent;

use crate::dto::state::SessionStateDto;

/// Logs `event` if it is worth keeping.
pub fn record(event: &EngineEvent) {
    match event {
        EngineEvent::TranslationEnabledChanged(on) => log::info!("translation enabled: {on}"),
        EngineEvent::TranslationPausedChanged(paused) => {
            log::info!("translation paused: {paused}");
        }
        EngineEvent::StateChanged { direction, state } => {
            let state = SessionStateDto::from(*state);
            log::info!(
                "{direction:?} state: {}{}",
                state.name,
                state
                    .block_cause
                    .map(|cause| format!(" ({cause})"))
                    .unwrap_or_default()
            );
        }
        EngineEvent::Error { direction, code } => {
            log::warn!("error {code} (direction: {direction:?})");
        }
        EngineEvent::ApiKeyPresenceChanged(present) => log::info!("API key present: {present}"),
        EngineEvent::ApiKeysChanged(keys) => log::info!(
            "API keys: free {}, paid {}, in use {:?}",
            keys.free,
            keys.paid,
            keys.active
        ),
        EngineEvent::SpendingAlert(alert) => {
            log::info!("spending threshold reached: {:?}", alert.period)
        }
        EngineEvent::SavedUsageChanged(state) => log::info!("saved usage: {state:?}"),
        EngineEvent::KeyInUseChanged => log::info!("API key in use changed"),
        EngineEvent::DevicesChanged => log::info!("devices changed"),
        EngineEvent::LatencyMeasured { direction, latency } => {
            log::debug!("{direction:?} latency: {} ms", latency.as_millis())
        }
        EngineEvent::PlaybackSummary {
            direction,
            gaps,
            gap_ms,
            stall_ms,
            max_backlog_ms,
        } => log::info!(
            "{direction:?} playback: {gaps} gaps, {gap_ms} ms; output stalled {stall_ms} ms; longest backlog {max_backlog_ms} ms"
        ),
        EngineEvent::ConnectionChanged { direction, quality } => {
            log::info!("{direction:?} connection: {quality:?}")
        }
        EngineEvent::UntranslatedChanged {
            direction,
            untranslated,
        } => log::info!("{direction:?} speech left untranslated: {untranslated}"),
        _ => {}
    }
}
