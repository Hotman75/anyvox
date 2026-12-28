//! How the engine applies each [`EngineCommand`].

use crate::api::command::EngineCommand;
use crate::api::event::EngineEvent;
use crate::api::try_voice::TryVoiceOutcome;
use crate::config::favorite_languages::normalize_favorites;
use crate::config::favorite_voices::normalize_favorite_voices;
use crate::config::mode::Mode;
use crate::config::original_volume::floored;
use crate::config::received_as::ReceivedAs;
use crate::engine::engine::Engine;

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
            EngineCommand::SetTranslationPaused(paused) => self.set_paused(paused),
            EngineCommand::ToggleTranslationPaused => {
                self.set_paused(!self.snapshot.translation_paused);
            }
            EngineCommand::SetCallScope(scope) => self.set_call_scope(scope),
            EngineCommand::SetLanguages(pair) => {
                if self.edit_settings(|s| s.languages = Some(pair)) {
                    self.configure_session();
                }
            }
            EngineCommand::SetVoice(voice) => {
                if self.edit_settings(|s| s.voice_outbound = voice) {
                    self.configure_session();
                }
            }
            EngineCommand::SetInboundVoice(voice) => {
                if self.edit_settings(|s| s.voice_inbound = voice) {
                    self.configure_session();
                }
            }
            EngineCommand::SelectMicrophone(id) => {
                if self.edit_settings(|s| s.microphone = id) {
                    self.refresh_devices();
                }
            }
            EngineCommand::SelectHeadphones(id) => {
                // The "try my voice" mode and the inbound direction play there.
                if self.edit_settings(|s| s.headphones = id) {
                    self.refresh_devices();
                }
            }
            EngineCommand::SelectCallApp(app) => {
                let same = app == self.snapshot.settings.call_app;
                if self.unlocked(Mode::Call, same) && self.edit_settings(|s| s.call_app = app) {
                    self.refresh_devices();
                    self.apply_activity();
                }
            }
            EngineCommand::SelectListenApp(app) => {
                let same = app == self.snapshot.settings.listen_app;
                if self.unlocked(Mode::Listen, same) && self.edit_settings(|s| s.listen_app = app) {
                    self.refresh_devices();
                    self.apply_activity();
                }
            }
            EngineCommand::SetOriginalVolume(volume) => {
                if self.edit_settings(|s| s.original_volume = floored(volume)) {
                    self.apply_original_volume();
                }
            }
            EngineCommand::SetDailyCap(cap) => self.set_daily_cap(cap),
            EngineCommand::SetMonthlyCap(cap) => self.set_monthly_cap(cap),
            EngineCommand::SetStopAtCap(on) => {
                // Applied by the publication below (`spending.rs`).
                self.edit_settings(|s| s.stop_at_cap = on);
            }
            EngineCommand::SetNotifySpending(on) => {
                self.edit_settings(|s| s.notify_spending = on);
            }
            EngineCommand::SetCheckUpdates(on) => {
                self.edit_settings(|s| s.check_updates = on);
            }
            EngineCommand::DismissUsageReset => self.dismiss_usage_reset(),
            EngineCommand::SetStartMode(mode) => {
                self.edit_settings(|s| s.start_mode = mode);
            }
            EngineCommand::SetToggleShortcut(shortcut) => {
                self.edit_settings(|s| s.toggle_shortcut = shortcut);
            }
            EngineCommand::SetPauseShortcut(shortcut) => {
                self.edit_settings(|s| s.pause_shortcut = shortcut);
            }
            EngineCommand::SetTypedShortcut(shortcut) => {
                self.edit_settings(|s| s.typed_shortcut = shortcut);
            }
            EngineCommand::SetTypedPinned(pinned) => {
                self.edit_settings(|s| s.typed_pinned = pinned);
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
            EngineCommand::SetFavoriteLanguages(codes) => {
                let favorites = normalize_favorites(codes);
                self.edit_settings(|s| s.favorite_languages = favorites);
            }
            EngineCommand::SetFavoriteVoices(names) => {
                let favorites = normalize_favorite_voices(names);
                self.edit_settings(|s| s.favorite_voices = favorites);
            }
            EngineCommand::SetCloseAction(action) => {
                self.edit_settings(|s| s.close_action = action);
            }
            EngineCommand::SetBubbleStyle(style) => {
                self.edit_settings(|s| s.bubble_style = style);
            }
            EngineCommand::SetReceivedAs(received) => {
                if self.edit_settings(|s| s.received_as = received) {
                    self.apply_playback_settings();
                }
            }
            EngineCommand::SetTextPanelOpen(open) => {
                if self.edit_settings(|s| s.text_panel_open = open) {
                    self.apply_playback_settings();
                }
            }
            EngineCommand::SetTextVisible(visible) => {
                self.text_visible = visible;
                self.apply_playback_settings();
            }
            EngineCommand::SetSubtitlesShown(shown) => {
                let changed = self.edit_settings(|s| {
                    s.subtitles.shown = shown;
                    // Nowhere left to read: the setting tells what is heard.
                    if !shown && !s.text_panel_open && s.received_as == ReceivedAs::Text {
                        s.received_as = ReceivedAs::VoiceAndText;
                    }
                });
                if changed {
                    self.apply_playback_settings();
                }
            }
            EngineCommand::SetSubtitlesPinned(pinned) => {
                if self.edit_settings(|s| s.subtitles.pinned = pinned) {
                    self.apply_playback_settings();
                }
            }
            EngineCommand::SetSubtitlesOwnWords(own) => {
                self.edit_settings(|s| s.subtitles.own_words = own);
            }
            EngineCommand::SetSubtitlesVisible(visible) => {
                self.subtitles_visible = visible;
                self.apply_playback_settings();
            }
            EngineCommand::SetSpeakerMode(on) => {
                if self.edit_settings(|s| s.speaker_mode = on) {
                    self.apply_playback_settings();
                }
            }
            EngineCommand::SetTranslationVolume(volume) => {
                if self.edit_settings(|s| s.translation_volume = volume) {
                    self.apply_playback_settings();
                }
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
            EngineCommand::SetApiKey { slot, key } => {
                if let Err(code) = self.store_key(slot, &key) {
                    self.report(code);
                }
            }
            EngineCommand::SetApiKeyConfirmed { slot, key, reply } => {
                let answer = self.store_key(slot, &key);
                self.replies.push((reply, answer));
            }
            EngineCommand::ClearApiKey(slot) => self.clear_key(slot),
            EngineCommand::SelectApiKey { slot, reply } => {
                let answer = self.select_key(slot);
                self.replies.push((reply, answer));
            }
            EngineCommand::SetLevelsSubscribed(on) => self.levels_subscribed = on,
            EngineCommand::SetMode(mode) => {
                self.try_voice_outcome = TryVoiceOutcome::None;
                self.set_mode(mode);
            }
            EngineCommand::FinishTryVoice => self.finish_try_voice(),
            EngineCommand::SetSpeakOutput(output) => self.set_speak_output(output),
            EngineCommand::SetSpeakPlayback(playback) => self.set_speak_playback(playback),
            EngineCommand::SetSpeakEchoGuard(on) => self.set_speak_echo_guard(on),
            EngineCommand::SetRecordingFolder(folder) => {
                self.edit_settings(|s| s.recording_folder = folder);
            }
            EngineCommand::TakeRecording(reply) => self.take_recording(reply),
            EngineCommand::DiscardRecording => self.discard_recording(),
            EngineCommand::DiscardRecordingIf(saved) => self.discard_recording_if(&saved),
            EngineCommand::SetRecordingSaving(on) => self.recording_saving = on,
            EngineCommand::AddTextUsage { tokens, paid } => self.add_text_usage(tokens, paid),
            EngineCommand::Shutdown => self.shutdown(),
        }
        self.publish(now);
    }

    fn set_translation(&mut self, on: bool) {
        // The switch runs the modes it drives: from a mode translating on
        // its own ("try my voice"), translation switched on means a call,
        // and switched off it stops whatever runs: either way that mode
        // stops first.
        if self.assembly().always_on() {
            self.set_mode(Mode::Call);
        }
        self.switch_translation(on);
    }

    /// Flips the global switch and applies it to the chains. Refused with
    /// [`ErrorCode::RecordingPending`](crate::error::ErrorCode::RecordingPending)
    /// when it would record over the recording not saved yet, and with
    /// [`ErrorCode::BudgetReached`](crate::error::ErrorCode::BudgetReached)
    /// while the month's cap is spent.
    pub(super) fn switch_translation(&mut self, on: bool) {
        if on && !self.toggle.is_on() && self.recording_pending() {
            self.report(crate::error::ErrorCode::RecordingPending);
            return;
        }
        if on && !self.toggle.is_on() && self.budget_reached() {
            self.report(crate::error::ErrorCode::BudgetReached);
            return;
        }
        let now = self.deps.clock.now();
        if !self.toggle.set(on, now) {
            return;
        }
        if on {
            self.start_playback_summary();
            self.start_usage_session(now);
        } else {
            self.accounts.save_soon();
            self.emit_playback_summary();
        }
        self.snapshot.translation_enabled = on;
        self.mark_changed();
        self.events
            .push_back(EngineEvent::TranslationEnabledChanged(on));
        self.apply_activity();
        if !on {
            // A stop ends the pause: switched on again, translation runs.
            // Lifted once the directions are off, so that the resume opens
            // nothing on the way out.
            self.set_paused(false);
        }
    }

    /// Switches mode, stopping the current one first: translation is
    /// switched off (the listened application is set back to its own
    /// level), a sentence playing fades out and the one in memory is
    /// dropped. The session is not handed over (a fresh supervisor serves
    /// the new mode) and the output moves to the new mode's endpoint, its
    /// missing-device error reported anew.
    pub(super) fn set_mode(&mut self, mode: Mode) {
        if mode == self.snapshot.mode {
            return;
        }
        let now = self.deps.clock.now();
        self.switch_translation(false);
        self.outbound
            .set_whole_sentence(None, now, &mut self.events);
        self.outbound.set_active(false, now, &mut self.events);
        self.inbound.set_active(false, now, &mut self.events);
        self.renew_supervisor();
        self.snapshot.mode = mode;
        self.reassemble();
        self.mark_changed();
        self.events.push_back(EngineEvent::ModeChanged(mode));
        self.enter_assembly();
        self.outbound.forget_output_error();
        self.inbound.forget_output_error();
        self.refresh_devices();
        self.apply_activity();
        if self.assembly().always_on() && self.budget_reached() {
            // Its sessions stay blocked: say why.
            self.report(crate::error::ErrorCode::BudgetReached);
        }
    }

    fn shutdown(&mut self) {
        self.set_translation(false);
        self.restore_listen_volume();
        let now = self.deps.clock.now();
        self.outbound.shutdown(now, &mut self.events);
        self.inbound.shutdown(now, &mut self.events);
        // The last publication waits for no interval: counters and usage
        // held back by their once-a-second limit go out now.
        self.last_counters = None;
        self.last_usage = None;
        self.shut_down = true;
    }
}
