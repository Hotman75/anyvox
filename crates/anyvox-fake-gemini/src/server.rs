//! The fake server: listens on `127.0.0.1`, routes each connection to the
//! WebSocket endpoint, to the voice list or to the speech requests.

use std::fmt;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::net::TcpListener;
use tokio::task::JoinSet;

use crate::recorder::Recorder;
use crate::scenario::Scenario;
use crate::timescale::TimeScale;
use crate::{connection, generate_content, interactions, request_head, voices};

/// Path of the Live API WebSocket endpoint (as on the real service).
pub const LIVE_PATH: &str =
    "/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
/// Path of the voice list (as on the real service).
pub const VOICES_PATH: &str = "/v1beta/voices";
/// Path of the speech requests (as on the real service).
pub const INTERACTIONS_PATH: &str = "/v1beta/interactions";
/// Path the models are under (as on the real service).
pub const MODELS_PATH: &str = "/v1beta/models";

/// Settings of a fake server.
#[derive(Clone)]
pub struct FakeConfig {
    /// The only key the fake accepts in `x-goog-api-key`.
    pub api_key: String,
    /// Behaviour of every WebSocket connection.
    pub scenario: Scenario,
    /// Speed of scenario time.
    pub time_scale: TimeScale,
    /// Prebuilt voice ids returned by the voice list.
    pub voices: Vec<String>,
    /// Voices per page when the client does not ask for a page size.
    pub voices_page_size: usize,
    /// Answers the voice list with this HTTP status instead (a `3xx` with a
    /// `Location` back to the voice list).
    pub voices_status: Option<u16>,
    /// Answers the speech requests with this HTTP status instead.
    pub interactions_status: Option<u16>,
    /// Answers the typed texts with this HTTP status instead.
    pub text_status: Option<u16>,
}

impl FakeConfig {
    /// Normal scenario, real time, three made-up voices, pages of 2.
    pub fn new(api_key: &str) -> Self {
        Self {
            api_key: api_key.to_owned(),
            scenario: Scenario::normal(),
            time_scale: TimeScale::REAL_TIME,
            voices: ["FakeVoiceA", "FakeVoiceB", "FakeVoiceC"]
                .map(str::to_owned)
                .to_vec(),
            voices_page_size: 2,
            voices_status: None,
            interactions_status: None,
            text_status: None,
        }
    }

    /// Same settings with `scenario`.
    pub fn with_scenario(mut self, scenario: Scenario) -> Self {
        self.scenario = scenario;
        self
    }

    /// Same settings with `time_scale`.
    pub fn with_time_scale(mut self, time_scale: TimeScale) -> Self {
        self.time_scale = time_scale;
        self
    }
}

impl fmt::Debug for FakeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeConfig")
            .field("api_key", &"<redacted>")
            .field("scenario", &self.scenario)
            .field("time_scale", &self.time_scale)
            .field("voices", &self.voices)
            .field("voices_page_size", &self.voices_page_size)
            .field("voices_status", &self.voices_status)
            .field("interactions_status", &self.interactions_status)
            .field("text_status", &self.text_status)
            .finish()
    }
}

/// State shared by every connection of one server.
#[derive(Debug)]
pub(crate) struct ServerState {
    pub(crate) config: FakeConfig,
    pub(crate) recorder: Recorder,
}

/// A running fake server. Dropping it stops the server and every
/// connection.
#[derive(Debug)]
pub struct FakeGemini {
    addr: SocketAddr,
    recorder: Recorder,
    tasks: Arc<Mutex<JoinSet<()>>>,
}

impl FakeGemini {
    /// Starts listening on a free port of `127.0.0.1`. Must run inside a
    /// Tokio runtime with time and I/O enabled.
    pub async fn start(config: FakeConfig) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let addr = listener.local_addr()?;
        let recorder = Recorder::default();
        let state = Arc::new(ServerState {
            config,
            recorder: recorder.clone(),
        });
        let tasks = Arc::new(Mutex::new(JoinSet::new()));
        let accept_tasks = Arc::clone(&tasks);
        lock(&tasks).spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let state = Arc::clone(&state);
                lock(&accept_tasks).spawn(async move {
                    let Some(head) = request_head::peek(&stream).await else {
                        return;
                    };
                    match head.path() {
                        VOICES_PATH => voices::serve(stream, head, &state).await,
                        path if path.starts_with(MODELS_PATH) => {
                            generate_content::serve(stream, head, &state).await;
                        }
                        INTERACTIONS_PATH => interactions::serve(stream, head, &state).await,
                        _ => connection::serve(stream, &state).await,
                    }
                });
            }
        });
        Ok(Self {
            addr,
            recorder,
            tasks,
        })
    }

    /// Listening address.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// URL of the WebSocket endpoint.
    pub fn ws_url(&self) -> String {
        format!("ws://{}{LIVE_PATH}", self.addr)
    }

    /// URL of the voice list.
    pub fn voices_url(&self) -> String {
        format!("http://{}{VOICES_PATH}", self.addr)
    }

    /// URL the models are under.
    pub fn models_url(&self) -> String {
        format!("http://{}{MODELS_PATH}", self.addr)
    }

    /// URL of the speech requests.
    pub fn interactions_url(&self) -> String {
        format!("http://{}{INTERACTIONS_PATH}", self.addr)
    }

    /// What clients sent so far.
    pub fn recorder(&self) -> &Recorder {
        &self.recorder
    }
}

impl Drop for FakeGemini {
    fn drop(&mut self) {
        lock(&self.tasks).abort_all();
    }
}

fn lock(tasks: &Mutex<JoinSet<()>>) -> std::sync::MutexGuard<'_, JoinSet<()>> {
    tasks.lock().unwrap_or_else(PoisonError::into_inner)
}
