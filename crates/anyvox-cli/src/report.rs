//! Summary of a `run`: counts, durations and error codes only.

use std::time::Duration;

use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::snapshot::DirectionSnapshot;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::direction::Direction;
use anyvox_core::error::ErrorCode;
use anyvox_fake_gemini::ConnectionRecord;

use crate::console;

/// What the engine reported during the run.
#[derive(Debug, Default)]
pub struct Report {
    errors: Vec<ErrorCode>,
    latencies: Vec<Duration>,
    /// The same latencies, with their direction.
    directed: Vec<(Direction, Duration)>,
}

impl Report {
    /// Keeps what matters from one engine event.
    pub fn record(&mut self, event: &EngineEvent) {
        match event {
            EngineEvent::Error { code, .. } if !self.errors.contains(code) => {
                self.errors.push(*code);
            }
            EngineEvent::LatencyMeasured { direction, latency } => {
                self.latencies.push(*latency);
                self.directed.push((*direction, *latency));
            }
            _ => {}
        }
    }

    /// Whether the engine reported at least one error.
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    /// Codes of the errors reported, each once.
    pub fn error_codes(&self) -> Vec<&'static str> {
        self.errors.iter().map(|code| code.as_str()).collect()
    }

    /// Latencies measured by the engine, in order.
    pub fn latencies(&self) -> &[Duration] {
        &self.latencies
    }

    /// Latencies measured by the engine for `direction`, in order.
    pub fn latencies_of(&self, direction: Direction) -> Vec<Duration> {
        self.directed
            .iter()
            .filter(|(d, _)| *d == direction)
            .map(|(_, latency)| *latency)
            .collect()
    }

    /// Prints the summary.
    pub fn print(
        &self,
        input_samples: usize,
        output_samples: usize,
        underrun: Option<u64>,
        outbound: &DirectionSnapshot,
        connections: &[ConnectionRecord],
    ) {
        console::out(format_args!(
            "input {:.2} s, output {:.2} s",
            seconds(input_samples),
            seconds(output_samples)
        ));
        let audio_messages: usize = connections.iter().map(|c| c.audio_messages).sum();
        let stream_ends: usize = connections.iter().map(|c| c.stream_ends).sum();
        console::out(format_args!(
            "sessions {}, audio messages {audio_messages}, stream ends {stream_ends}",
            connections.len()
        ));
        let latencies: Vec<String> = self
            .latencies
            .iter()
            .map(|latency| format!("{} ms", latency.as_millis()))
            .collect();
        console::out(format_args!(
            "latency measured: [{}], median {}",
            latencies.join(", "),
            outbound
                .median_latency
                .map_or_else(|| "none".to_owned(), |m| format!("{} ms", m.as_millis()))
        ));
        console::out(format_args!(
            "lost translation blocks {}",
            outbound.dropped_translation
        ));
        console::out(format_args!(
            "dropped outgoing chunks {}, send refusals {}",
            outbound.dropped_outgoing, outbound.send_errors
        ));
        if let Some(underrun) = underrun {
            console::out(format_args!("output underrun samples {underrun}"));
        }
        if !self.errors.is_empty() {
            let codes: Vec<&str> = self.errors.iter().map(|code| code.as_str()).collect();
            console::out(format_args!("errors: {}", codes.join(", ")));
        }
    }
}

fn seconds(samples: usize) -> f64 {
    samples as f64 / f64::from(INTERNAL_SAMPLE_RATE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_kept_once_each() {
        let mut report = Report::default();
        report.record(&EngineEvent::TranslationEnabledChanged(true));
        assert!(!report.has_errors());
        let error = EngineEvent::Error {
            direction: None,
            code: ErrorCode::Internal,
        };
        report.record(&error);
        report.record(&error);
        assert!(report.has_errors());
        assert_eq!(report.errors, vec![ErrorCode::Internal]);
        assert_eq!(report.error_codes(), vec![ErrorCode::Internal.as_str()]);
        report.record(&EngineEvent::LatencyMeasured {
            direction: Direction::Outbound,
            latency: Duration::from_millis(400),
        });
        report.record(&EngineEvent::LatencyMeasured {
            direction: Direction::Inbound,
            latency: Duration::from_millis(500),
        });
        assert_eq!(
            report.latencies(),
            &[Duration::from_millis(400), Duration::from_millis(500)]
        );
        assert_eq!(
            report.latencies_of(Direction::Inbound),
            vec![Duration::from_millis(500)]
        );
    }
}
