//! Production assembly: Windows audio, the Gemini client, the settings file
//! and the credential store around the core engine. The same assembly as
//! the console's, with real adapters; no business logic here.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread::JoinHandle;
use std::time::Duration;

use anyvox_audio_win::{
    VbCableVirtualMic, WasapiAppCatalog, WasapiAppVolume, WasapiDeviceCatalog, engine_thread,
};
use anyvox_core::api::event::EngineEvent;
use anyvox_core::engine::engine::EngineDeps;
use anyvox_core::engine::handle::EngineHandle;
use anyvox_core::engine::worker::{self, EngineWorker};
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::active_key::{ActiveKeyCell, ActiveKeyStore};
use anyvox_core::ports::app_audio::{AppAudioCatalog, NoAppAudio};
use anyvox_core::ports::app_volume::{AppVolume, NoAppVolume};
use anyvox_core::ports::clock::MonotonicClock;
use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::session::policy::Policy;
use anyvox_gemini::{GeminiConnector, GeminiVoiceCatalog, GeminiVoicePreview, ModelCell};
use anyvox_separation::{LocalSeparation, LocalVoicePrints};
use anyvox_store::{
    CredentialSecretStore, DataDir, DeferredUsageStore, JsonSettingsStore, JsonUsageStore,
    JsonVolumeRestore, LocalCalendar, people_voices_file, pricing_file, voice_sentences_file,
};
use tokio::runtime::Runtime;

use crate::voices::Voices;
use crate::voices::output::SystemOutput;

/// Longest wait for the client's tasks when the application quits.
const RUNTIME_SHUTDOWN: Duration = Duration::from_secs(1);

/// A started engine: its handle, its events (for the bridge) and what keeps
/// it alive.
#[derive(Debug)]
pub struct Started {
    /// Commands and snapshot.
    pub handle: EngineHandle,
    /// Events, to hand to the bridge.
    pub events: Receiver<EngineEvent>,
    /// The prebuilt voices, listed and spoken with the key in use.
    pub voices: Voices,
    /// Voice separation, as the engine uses it.
    pub separation: LocalSeparation,
    /// Recognition of each person by their voice, as the engine uses it.
    pub voice_prints: LocalVoicePrints,
    /// Keeps the engine running until dropped.
    pub wiring: Wiring,
}

/// Owns the engine thread, the bridge thread and the client's runtime.
/// Dropping it stops the engine (sessions closed), waits for the bridge to
/// drain, then stops the runtime.
pub struct Wiring {
    worker: Option<EngineWorker>,
    bridge: Option<JoinHandle<()>>,
    runtime: Option<Runtime>,
}

impl fmt::Debug for Wiring {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Wiring")
            .field("running", &self.worker.is_some())
            .finish_non_exhaustive()
    }
}

impl Wiring {
    /// Keeps the bridge thread, joined when the engine stops.
    pub fn attach_bridge(&mut self, bridge: JoinHandle<()>) {
        self.bridge = Some(bridge);
    }
}

impl Drop for Wiring {
    fn drop(&mut self) {
        // Closes the sessions on the runtime, then the event channel.
        drop(self.worker.take());
        if let Some(bridge) = self.bridge.take() {
            let _ = bridge.join();
        }
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(RUNTIME_SHUTDOWN);
        }
    }
}

/// Starts the engine on the system's devices, the user's settings in
/// `data_dir` and the key in the credential store; each session asks for the
/// model `model` names then. Translation starts off.
pub fn start(data_dir: &DataDir, model: ModelCell) -> Result<Started, ErrorCode> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("anyvox-client")
        .enable_all()
        .build()
        .map_err(|_| ErrorCode::Internal)?;
    let vault = Arc::new(CredentialSecretStore::production());
    // The engine picks the slot; the client reads the key in use through it.
    let active_key = ActiveKeyCell::default();
    let secrets: Arc<dyn SecretStore> =
        Arc::new(ActiveKeyStore::new(vault.clone(), active_key.clone()));
    let voices = Voices::new(
        Arc::new(GeminiVoiceCatalog::new(secrets.clone())),
        Arc::new(GeminiVoicePreview::new(secrets.clone())),
        Arc::new(SystemOutput),
        voice_sentences_file::embedded().map_err(|_| ErrorCode::Internal)?,
    );
    let catalog = Arc::new(WasapiDeviceCatalog::new()?);
    // Without per-application capture the app still translates outbound.
    let apps: Arc<dyn AppAudioCatalog> = match WasapiAppCatalog::new() {
        Ok(apps) => Arc::new(apps),
        Err(_) => Arc::new(NoAppAudio),
    };
    // Without the applications' own volume, "listen" mode lowers nothing.
    let app_volume: Arc<dyn AppVolume> = match WasapiAppVolume::new() {
        Ok(volume) => Arc::new(volume),
        Err(_) => Arc::new(NoAppVolume),
    };
    let separation = LocalSeparation::new(data_dir.separation_path());
    let voice_prints = LocalVoicePrints::new(data_dir.separation_path());
    let deps = EngineDeps {
        clock: Arc::new(MonotonicClock::new()),
        connector: Arc::new(
            GeminiConnector::new(runtime.handle().clone(), secrets.clone()).with_model(model),
        ),
        devices: catalog,
        apps,
        virtual_mic: Arc::new(VbCableVirtualMic::new()),
        keys: vault,
        active_key,
        settings: Arc::new(JsonSettingsStore::new(data_dir)),
        app_volume,
        volume_restore: Arc::new(JsonVolumeRestore::new(data_dir)),
        // Dropped with the engine: what is still to be written is, then.
        usage: Arc::new(DeferredUsageStore::new(Arc::new(JsonUsageStore::new(
            data_dir,
        )))),
        calendar: Arc::new(LocalCalendar),
        pricing: pricing_file::embedded().map_err(|_| ErrorCode::Internal)?,
        separation: Arc::new(separation.clone()),
        voice_prints: Arc::new(voice_prints.clone()),
        people_voices: people_voices_file::embedded().map_err(|_| ErrorCode::Internal)?,
    };
    let (handle, events, worker) = worker::spawn_prepared(deps, Policy::default(), engine_thread)
        .map_err(|_| ErrorCode::Internal)?;
    Ok(Started {
        handle,
        events,
        voices,
        separation,
        voice_prints,
        wiring: Wiring {
            worker: Some(worker),
            bridge: None,
            runtime: Some(runtime),
        },
    })
}
