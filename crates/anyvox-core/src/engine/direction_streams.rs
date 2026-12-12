//! Device streams of the outbound direction: the microphone and the
//! virtual cable are opened, checked and closed here, and the processed
//! block is written to the cable with drift correction.

use crate::api::event::EngineEvent;
use crate::audio::format::BLOCK_SAMPLES;
use crate::config::direction::Direction;
use crate::engine::direction::{Events, OutboundDirection};
use crate::error::ErrorCode;
use crate::ports::devices::{DeviceCatalog, DeviceId};

impl OutboundDirection {
    /// Opens, keeps or closes the microphone and cable streams.
    pub fn sync_streams(
        &mut self,
        catalog: &dyn DeviceCatalog,
        microphone: Option<&DeviceId>,
        cable: Option<&DeviceId>,
        events: &mut Events,
    ) {
        self.sync_streams_to(
            catalog,
            microphone,
            cable,
            ErrorCode::VirtualMicMissing,
            events,
        );
    }

    /// Opens, keeps or closes the microphone stream and the output stream
    /// on `output` (the cable, or the headphones); `missing` is reported
    /// when there is no output.
    pub fn sync_streams_to(
        &mut self,
        catalog: &dyn DeviceCatalog,
        microphone: Option<&DeviceId>,
        output: Option<&DeviceId>,
        missing: ErrorCode,
        events: &mut Events,
    ) {
        let (_, error) = self
            .source
            .sync(microphone, ErrorCode::DeviceNotFound, |id| {
                catalog.open_capture(id)
            });
        self.report(error, events);
        let (opened, error) = self
            .sink
            .sync(output, missing, |id| catalog.open_render(id));
        self.report(error, events);
        if opened {
            self.prime_sink();
        }
        if self.streams_complete() {
            self.state.clear_error_if(|code| {
                matches!(
                    code,
                    ErrorCode::DeviceNotFound
                        | ErrorCode::DeviceLost
                        | ErrorCode::DeviceUnavailable
                        | ErrorCode::VirtualMicMissing
                )
            });
        }
    }

    /// Reports the output's missing-device error anew: the output endpoint
    /// changes with the mode.
    pub fn forget_output_error(&mut self) {
        self.sink.forget_reported();
    }

    /// Whether both streams are open.
    pub fn streams_complete(&self) -> bool {
        self.source.is_open() && self.sink.is_open()
    }

    /// Closes both streams.
    pub fn close_streams(&mut self) {
        self.source.close();
        self.sink.close();
    }

    /// Drops streams their adapters gave up on, reporting why.
    pub fn check_streams(&mut self, events: &mut Events) {
        let error = self.source.check(|s| s.health());
        self.report(error, events);
        let error = self.sink.check(|s| s.health());
        self.report(error, events);
    }

    /// Corrects drift and writes the processed block to the output.
    pub(super) fn write_out(&mut self) {
        let Some(sink) = self.sink.stream() else {
            return;
        };
        let queued = sink.fill().queued;
        let (len, _) = self
            .drift
            .process(self.out.samples(), queued, &mut self.stretched);
        sink.write(&self.stretched[..len]);
    }

    /// Fills a new cable stream up to the drift target, so the first blocks
    /// do not run it dry.
    fn prime_sink(&mut self) {
        self.drift.reset();
        let target = self.drift.config().target;
        if let Some(sink) = self.sink.stream() {
            let silence = [0.0_f32; BLOCK_SAMPLES];
            let mut left = target;
            while left > 0 {
                let count = left.min(BLOCK_SAMPLES);
                if sink.write(&silence[..count]) == 0 {
                    break;
                }
                left -= count;
            }
        }
    }

    /// Records and announces a stream error.
    pub(super) fn report(&mut self, error: Option<ErrorCode>, events: &mut Events) {
        if let Some(code) = error {
            self.state.set_error(code);
            events.push_back(EngineEvent::Error {
                direction: Some(Direction::Outbound),
                code,
            });
        }
    }
}
