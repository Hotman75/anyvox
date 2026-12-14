//! The service `run` and `listen` translate with: the local fake server, or
//! the real Gemini service (`--free-key`).

use std::sync::Arc;

use anyvox_core::ports::active_key::ActiveKeyCell;
use anyvox_core::ports::key_vault::KeyVault;
use anyvox_core::ports::translation::TranslationConnector;
use anyvox_fake_gemini::{ConnectionRecord, Scenario};

use crate::args::RunArgs;
use crate::real_service::RealService;
use crate::service::LocalService;

/// Fake server or real service.
#[derive(Debug)]
pub enum RunService {
    Local(LocalService),
    Real(RealService),
}

impl RunService {
    /// Starts what `args` asks for.
    pub fn start(args: &RunArgs) -> std::io::Result<Self> {
        if args.free_key {
            return RealService::start().map(Self::Real);
        }
        let mut scenario = match args.jitter {
            Some(jitter) => Scenario::jitter(jitter),
            None => Scenario::normal(),
        };
        if let Some(latency) = args.latency {
            scenario = latency_over(scenario, latency);
        }
        LocalService::start_scenario(scenario).map(Self::Local)
    }

    /// The real service with the free key if `free_key`, otherwise the
    /// fake server with `latency` before its answers.
    pub fn start_plain(
        free_key: bool,
        latency: Option<std::time::Duration>,
    ) -> std::io::Result<Self> {
        if free_key {
            RealService::start().map(Self::Real)
        } else {
            LocalService::start(latency).map(Self::Local)
        }
    }

    pub fn connector(&self) -> Arc<dyn TranslationConnector> {
        match self {
            Self::Local(service) => service.connector(),
            Self::Real(service) => service.connector(),
        }
    }

    pub fn key_vault(&self) -> Arc<dyn KeyVault> {
        match self {
            Self::Local(service) => service.key_vault(),
            Self::Real(service) => service.key_vault(),
        }
    }

    pub fn active_key(&self) -> ActiveKeyCell {
        match self {
            Self::Local(service) => service.active_key(),
            Self::Real(service) => service.active_key(),
        }
    }

    /// Connections the fake server received (none for the real service).
    pub fn connections(&self) -> Vec<ConnectionRecord> {
        match self {
            Self::Local(service) => service.connections(),
            Self::Real(_) => Vec::new(),
        }
    }

    /// Whether the connection count is known.
    pub fn counts_connections(&self) -> bool {
        matches!(self, Self::Local(_))
    }
}

/// `scenario` with `latency` added before its answers.
fn latency_over(mut scenario: Scenario, latency: std::time::Duration) -> Scenario {
    let delayed = Scenario::latency(latency);
    scenario.setup = delayed.setup;
    scenario.translate.pacing.latency = latency;
    scenario
}
