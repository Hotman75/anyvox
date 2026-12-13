//! How the engine applies each [`EngineCommand`].

use crate::api::command::EngineCommand;
use crate::api::event::EngineEvent;
use crate::config::direction::Direction;
use crate::config::mode::Mode;
use crate::engine::engine::Engine;
use crate::error::ErrorCode;
use crate::ports::secrets::ApiKey;
use crate::session::state::BlockCause;

impl Engine {
    /// Applies `command` at once; its effects show in the snapshot and
    /// events right after the call.
    pub fn handle(&mut self, command: EngineCommand) {
        if self.shut_down {
            return;
        }
        let now = self.deps.clock.now();
        match command {
            EngineCommand::SetTranslationEnabled(on) => self.set_translation(on),
            EngineCommand::ToggleTranslation => self.set_translation(!self.toggle.is_on()),
            EngineCommand::SetDirectionEnabled { direction, enabled } => {
                let changed = self.edit_settings(|s| match direction {
                    Direction::Outbound => s.outbound_enabled = enabled,
                    Direction::Inbound => s.inbound_enabled = enabled,
                });
                if changed {
                    self.apply_activity();
                }
            }
            EngineCommand::SetLanguages(pair) => {
                if self.edit_settings(|s| s.languages = Some(pair)) {
                    self.configure_session();
                }
            }
            EngineCommand::SetVoice(voice) => {
                if self.edit_settings(|s| s.voice = voice) {
                    self.configure_session();
                }
            }
            EngineCommand::SelectMicrophone(id) => {
                if self.edit_settings(|s| s.microphone = id) {
                    self.refresh_devices();
                }
            }
            EngineCommand::SelectHeadphones(id) => {
                if self.edit_settings(|s| s.headphones = id) && self.snapshot.mode == Mode::TryVoice
                {
                    self.refresh_devices();
                }
            }
            EngineCommand::SelectCallApp(app) => {
                self.edit_settings(|s| s.call_app = app);
            }
            EngineCommand::SetMonthlyCap(cap) => {
                self.edit_settings(|s| s.monthly_cap = cap);
            }
            EngineCommand::SetCurrency(currency) => {
                self.edit_settings(|s| s.currency = currency);
            }
            EngineCommand::SetUiLanguage(language) => {
                self.edit_settings(|s| s.ui_language = language);
            }
            EngineCommand::SetPillVisible(visible) => {
                self.edit_settings(|s| s.pill_visible = visible);
            }
            EngineCommand::SetSpeakerMode(on) => {
                self.edit_settings(|s| s.speaker_mode = on);
            }
            EngineCommand::SetTranslationVolume(volume) => {
                self.edit_settings(|s| s.translation_volume = volume);
            }
            EngineCommand::SetHearOwnTranslation(on) => {
                self.edit_settings(|s| s.hear_own_translation = on);
            }
            EngineCommand::SetTheme(theme) => {
                self.edit_settings(|s| s.theme = theme);
            }
            EngineCommand::SetOnboardingDone(done) => {
                self.edit_settings(|s| s.onboarding_done = done);
            }
            EngineCommand::SetConsentAccepted(accepted) => {
                self.edit_settings(|s| s.consent_accepted = accepted);
            }
            EngineCommand::SetApiKey(key) => {
                if let Err(code) = self.store_key(&key) {
                    self.events.push_back(EngineEvent::Error {
                        direction: None,
                        code,
                    });
                }
            }
            EngineCommand::SetApiKeyConfirmed { key, reply } => {
                reply.send(self.store_key(&key));
            }
            EngineCommand::ClearApiKey => self.clear_key(),
            EngineCommand::SetLevelsSubscribed(on) => self.levels_subscribed = on,
            EngineCommand::SetMode(mode) => self.set_mode(mode),
            EngineCommand::Shutdown => self.shutdown(),
        }
        self.publish(now);
    }

    fn set_translation(&mut self, on: bool) {
        // Translation switched on means a call, and switched off it stops
        // whatever runs: either way the "try my voice" mode stops first.
        if self.snapshot.mode != Mode::Call {
            self.set_mode(Mode::Call);
        }
        let now = self.deps.clock.now();
        if !self.toggle.set(on, now) {
            return;
        }
        self.snapshot.translation_enabled = on;
        self.mark_changed();
        self.events
            .push_back(EngineEvent::TranslationEnabledChanged(on));
        self.apply_activity();
    }

    /// Switches mode, stopping the current one first: leaving the call mode
    /// switches translation off, leaving "try my voice" fades out and drops
    /// the sentence in memory. The session is not handed over (a fresh
    /// supervisor serves the new mode) and the output moves to the new
    /// mode's endpoint, its missing-device error reported anew.
    fn set_mode(&mut self, mode: Mode) {
        let previous = self.snapshot.mode;
        if mode == previous {
            return;
        }
        let now = self.deps.clock.now();
        match previous {
            Mode::Call => self.set_translation(false),
            Mode::TryVoice => {
                self.outbound
                    .set_whole_sentence(false, now, &mut self.events);
            }
        }
        self.outbound.set_active(false, now, &mut self.events);
        self.renew_supervisor();
        self.snapshot.mode = mode;
        self.mark_changed();
        self.events.push_back(EngineEvent::ModeChanged(mode));
        if mode == Mode::TryVoice {
            self.outbound
                .set_whole_sentence(true, now, &mut self.events);
        }
        self.outbound.forget_output_error();
        self.refresh_devices();
        self.apply_activity();
    }

    /// Saves `key`; on failure nothing changes and the code is returned.
    fn store_key(&mut self, key: &ApiKey) -> Result<(), ErrorCode> {
        self.deps.secrets.save_api_key(key)?;
        self.set_key_present(true);
        // The block is lifted even while translation is off: the machine
        // keeps its cause then, and would fall back into it when switched on.
        if let Some(supervisor) = self.outbound.supervisor_mut()
            && matches!(
                supervisor.block_cause(),
                Some(BlockCause::KeyMissing | BlockCause::KeyRejected)
            )
        {
            supervisor.unblock();
        }
        self.outbound.refresh(&mut self.events);
        self.outbound.state_mut().clear_error_if(|code| {
            matches!(code, ErrorCode::ApiKeyMissing | ErrorCode::ApiKeyRejected)
        });
        Ok(())
    }

    fn clear_key(&mut self) {
        if let Err(code) = self.deps.secrets.delete_api_key() {
            self.events.push_back(EngineEvent::Error {
                direction: None,
                code,
            });
            return;
        }
        self.set_key_present(false);
        // No session may go on without a key: the open one is closed and
        // the direction waits for a new key.
        if let Some(supervisor) = self.outbound.supervisor_mut() {
            supervisor.block(BlockCause::KeyMissing);
        }
        self.outbound.refresh(&mut self.events);
    }

    fn set_key_present(&mut self, present: bool) {
        self.snapshot.api_key_present = present;
        self.mark_changed();
        self.events
            .push_back(EngineEvent::ApiKeyPresenceChanged(present));
    }

    fn shutdown(&mut self) {
        self.set_translation(false);
        let now = self.deps.clock.now();
        self.outbound.shutdown(now, &mut self.events);
        // The last publication waits for no interval: counters and usage
        // held back by their once-a-second limit go out now.
        self.last_counters = None;
        self.last_usage = None;
        self.shut_down = true;
    }
}
