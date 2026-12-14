//! Streams of a direction: the source (the microphone, or the call
//! application inbound) and the output (the virtual cable, or the
//! headphones) are opened, checked and closed here, and the processed block
//! is written to the output with drift correction.

use crate::api::event::EngineEvent;
use crate::audio::format::BLOCK_SAMPLES;
use crate::echo::features::BlockFeatures;
use crate::engine::direction::{Events, OutboundDirection};
use crate::engine::source_target::SourceTarget;
use crate::error::ErrorCode;
use crate::ports::app_audio::AppAudioCatalog;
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
        let microphone = microphone.cloned().map(SourceTarget::Device);
        self.sync_streams_to(
            catalog,
            None,
            microphone.as_ref(),
            cable,
            ErrorCode::VirtualMicMissing,
            events,
        );
    }

    /// Opens, keeps or closes the source stream on `source` (a capture
    /// device, or an application through `apps`) and the output stream on
    /// `output` (the cable, or the headphones); `missing` is reported when
    /// there is no output.
    pub fn sync_streams_to(
        &mut self,
        catalog: &dyn DeviceCatalog,
        apps: Option<&dyn AppAudioCatalog>,
        source: Option<&SourceTarget>,
        output: Option<&DeviceId>,
        missing: ErrorCode,
        events: &mut Events,
    ) {
        let missing_source = match source {
            Some(SourceTarget::App(_)) => ErrorCode::AppNotFound,
            _ => ErrorCode::DeviceNotFound,
        };
        let (_, error) = self
            .source
            .sync(source, missing_source, |target| match target {
                SourceTarget::Device(id) => catalog.open_capture(id),
                SourceTarget::App(app) => match apps {
                    Some(apps) => apps.open_capture(app),
                    None => Err(ErrorCode::AppCaptureUnsupported),
                },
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
                        | ErrorCode::AppNotFound
                        | ErrorCode::AppCaptureUnsupported
                        | ErrorCode::DeviceLost
                        | ErrorCode::DeviceUnavailable
                        | ErrorCode::VirtualMicMissing
                )
            });
        }
    }

    /// Opens, keeps or closes the microphone stream on `microphone` and
    /// closes the output: the translation is kept in memory, so no output
    /// is missing.
    pub fn sync_source_only(
        &mut self,
        catalog: &dyn DeviceCatalog,
        microphone: Option<&SourceTarget>,
        events: &mut Events,
    ) {
        let (_, error) =
            self.source.sync(
                microphone,
                ErrorCode::DeviceNotFound,
                |target| match target {
                    SourceTarget::Device(id) => catalog.open_capture(id),
                    SourceTarget::App(_) => Err(ErrorCode::AppCaptureUnsupported),
                },
            );
        self.report(error, events);
        self.sink.close();
        if self.source.is_open() {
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

    /// Whether the source stream is open.
    pub fn source_open(&self) -> bool {
        self.source.is_open()
    }

    /// Reports the output's missing-device error anew: the output endpoint
    /// changes with the mode.
    pub fn forget_output_error(&mut self) {
        self.sink.forget_reported();
    }

    /// Whether either stream is open (the direction hears or plays).
    pub fn any_stream_open(&self) -> bool {
        self.source.is_open() || self.sink.is_open()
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

    /// Corrects drift and writes the processed block to the output; its
    /// level goes into the envelope of what this direction played (echo).
    pub(super) fn write_out(&mut self) {
        let Some(sink) = self.sink.stream() else {
            // Nothing is heard from a missing output.
            self.played.push(0.0);
            return;
        };
        self.played
            .push_features(BlockFeatures::measure(self.out.samples()));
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
                direction: Some(self.direction),
                code,
            });
        }
    }
}
