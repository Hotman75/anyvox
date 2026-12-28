//! The month's cap, for what the shell itself asks of the service.

use anyvox_core::api::snapshot::EngineSnapshot;
use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::metrics::budget::is_reached;

/// Whether the month's cap is spent and stops spending, on the engine's own
/// condition: a paid key, and a user who asked to stop at the cap.
pub fn cap_spent(snapshot: &EngineSnapshot) -> bool {
    snapshot.api_keys.active == KeySlot::Paid
        && snapshot.settings.stop_at_cap
        && is_reached(snapshot.usage.month.cost, snapshot.settings.monthly_cap)
}
