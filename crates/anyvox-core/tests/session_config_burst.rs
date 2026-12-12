//! Bursts of configuration changes never hold more than three real
//! connections, closing ones included.

mod session_support;

use std::time::Duration;

use anyvox_core::session::state::SessionState;
use session_support::{Sim, config};

/// Ten changes on one direction while both talk, spaced 100 to 700 ms, with
/// closures taking 1.5 s: never more than three sessions open or closing,
/// and the last language wins.
#[test]
fn a_burst_of_ten_changes_stays_within_three_connections() {
    let mut sim = Sim::with_slow_close(2, Duration::from_millis(1_500));
    for dir in &mut sim.dirs {
        dir.sup.enable();
    }
    let talking = |_: usize, _: u64| true;
    sim.run_until(2_000, &talking);
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Streaming);
    assert_eq!(sim.dirs[1].sup.state(), SessionState::Streaming);

    let languages = ["fr", "de", "es", "it", "pt", "nl", "pl", "sv", "da", "fi"];
    for (i, language) in languages.iter().enumerate() {
        sim.dirs[0].sup.set_config(config(language));
        let spacing = if i % 3 == 2 { 700 } else { 100 };
        let until = sim.now + spacing;
        sim.run_until(until, &talking);
        assert!(sim.max_in_use() <= 3, "{} connections", sim.max_in_use());
    }
    let until = sim.now + 10_000;
    sim.run_until(until, &talking);

    assert!(sim.max_in_use() <= 3, "{} connections", sim.max_in_use());
    assert!(sim.max_in_use() >= 3, "the burst used the shared slot");
    assert!(sim.service.opens.len() < 2 + languages.len(), "debounced");
    assert_eq!(sim.dirs[0].sup.state(), SessionState::Streaming);
    assert_eq!(sim.dirs[1].sup.state(), SessionState::Streaming);
    let last = sim.handle.last().expect("a session");
    assert_eq!(last.config(), config("fi"));
    assert!(!last.is_closed());
    assert_eq!(sim.dirs[0].sup.open_sessions(), 1);
    assert_eq!(sim.dirs[0].sup.closing_sessions(), 0);
}
