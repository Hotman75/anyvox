//! The words of the translation reach the interface, and the user chooses
//! how they receive the others: voice, voice and text, or text alone. Text
//! alone never plays the voice nor lowers the application listened to, and
//! changes nothing for what the others hear.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::BLOCK_SAMPLES;
use anyvox_core::config::direction::Direction;
use anyvox_core::config::received_as::ReceivedAs;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::policy::Policy;
use anyvox_core::text::fragment::{TextFragment, TextKind};
use anyvox_testkit::memory_volume_restore::MemoryVolumeRestore;
use anyvox_testkit::signals;
use engine_support::listen::{
    ORIGINAL_LEVEL, RATE, assert_restored, close, echo, listen_settings, lowered_now, play,
    player_volume, speech_then_silence,
};
use engine_support::{Echo, Harness, block_peaks};

fn texts(h: &Harness) -> Vec<(Direction, TextFragment)> {
    h.events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::Text {
                direction,
                fragment,
            } => Some((*direction, fragment.clone())),
            _ => None,
        })
        .collect()
}

/// Text alone, in a window that shows it.
fn text_alone(h: &mut Harness) {
    h.command(EngineCommand::SetTextPanelOpen(true));
    h.command(EngineCommand::SetTextVisible(true));
    h.command(EngineCommand::SetReceivedAs(ReceivedAs::Text));
}

fn loudest(samples: &[f32]) -> f32 {
    block_peaks(samples).into_iter().fold(0.0, f32::max)
}

#[test]
fn the_words_of_a_session_reach_the_interface() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let quiet = signals::silence(RATE, Duration::from_millis(500));
    play(&mut h, &mut echo, &quiet);
    let spoken = TextFragment::new(TextKind::Spoken, "Hello");
    let translated = TextFragment::new(TextKind::Translated, "Bonjour");
    let session = h.service.sessions()[0].clone();
    assert!(session.emit(SessionEvent::Text(spoken.clone())));
    assert!(session.emit(SessionEvent::Text(translated.clone())));
    play(&mut h, &mut echo, &quiet);

    assert_eq!(
        texts(&h),
        [
            (Direction::Inbound, spoken),
            (Direction::Inbound, translated)
        ]
    );
}

#[test]
fn text_alone_plays_nothing_and_never_lowers_the_application() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    text_alone(&mut h);
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(&mut h, &mut echo, &speech_then_silence(5));

    assert!(
        !h.service.sessions()[0].sent_samples().is_empty(),
        "still translated"
    );
    assert!(loudest(&h.heard()) < 1e-3, "voice played");
    assert!(h.app_volume.writes().is_empty(), "application lowered");
    assert_eq!(h.player_level(), Some(ORIGINAL_LEVEL));
}

#[test]
fn choosing_text_alone_mid_sentence_silences_the_voice_and_restores_the_volume() {
    let (mut h, mut echo) = lowered_now();
    text_alone(&mut h);
    // The fade out and the volume ramp up.
    let speech = signals::speech_like(RATE, Duration::from_secs(4), 12);
    let (first, rest) = speech.split_at(speech.len() / 2);
    play(&mut h, &mut echo, first);
    let before = h.heard().len();
    play(&mut h, &mut echo, rest);

    assert!(loudest(&h.heard()[before..]) < 1e-3, "voice still played");
    assert_restored(&h);
}

#[test]
fn the_voice_comes_back_when_chosen_again() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    text_alone(&mut h);
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(&mut h, &mut echo, &speech_then_silence(5));
    h.command(EngineCommand::SetReceivedAs(ReceivedAs::VoiceAndText));
    let before = h.heard().len();
    play(&mut h, &mut echo, &speech_then_silence(6));

    let peaks = block_peaks(&h.heard()[before..]);
    assert!(peaks.iter().filter(|p| close(**p, 0.4)).count() > 50);
}

#[test]
fn text_alone_leaves_what_the_others_hear_unchanged() {
    let mut h = Harness::two_way(Policy::default());
    let mut echo = Echo::new(Duration::from_millis(500), vec![0.4]);
    text_alone(&mut h);
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(RATE, Duration::from_secs(4), 9);
    for block in speech.as_chunks::<BLOCK_SAMPLES>().0 {
        echo.serve(&h);
        h.step_two_way(block, &[0.0; BLOCK_SAMPLES]);
    }
    let cable = h.cable().expect("virtual microphone");
    assert!(loudest(&cable.written()) > 0.2, "own voice not sent");
}

#[test]
fn text_alone_saved_is_applied_at_the_next_start() {
    let mut settings = listen_settings();
    settings.received_as = ReceivedAs::Text;
    settings.text_panel_open = true;
    let mut h = Harness::with_volumes(
        Policy::default(),
        settings,
        player_volume(),
        MemoryVolumeRestore::new(),
    );
    h.add_listened_app();
    let mut echo = echo();
    h.command(EngineCommand::SetTextVisible(true));
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(&mut h, &mut echo, &speech_then_silence(5));

    assert!(!h.service.sessions()[0].sent_samples().is_empty());
    assert!(loudest(&h.heard()) < 1e-3, "voice played");
}

#[test]
fn without_a_window_to_read_the_voice_is_heard() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    text_alone(&mut h);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.command(EngineCommand::SetTextVisible(false));
    play(&mut h, &mut echo, &speech_then_silence(5));

    assert!(loudest(&h.heard()) > 0.2, "translation lost");
    assert_eq!(h.snapshot().settings.received_as, ReceivedAs::Text);
}

#[test]
fn with_the_panel_closed_the_voice_is_heard() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    text_alone(&mut h);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.command(EngineCommand::SetTextPanelOpen(false));
    play(&mut h, &mut echo, &speech_then_silence(5));

    assert!(loudest(&h.heard()) > 0.2, "translation lost");
}

/// Text alone, read in the subtitle band only.
fn text_alone_in_the_band(h: &mut Harness) {
    h.command(EngineCommand::SetSubtitlesShown(true));
    h.command(EngineCommand::SetSubtitlesVisible(true));
    h.command(EngineCommand::SetReceivedAs(ReceivedAs::Text));
}

#[test]
fn the_band_is_enough_to_read_text_alone() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    text_alone_in_the_band(&mut h);
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(&mut h, &mut echo, &speech_then_silence(5));

    assert!(loudest(&h.heard()) < 1e-3, "voice played");
}

#[test]
fn the_voice_is_heard_once_the_band_cannot_be_read() {
    for gone in [
        EngineCommand::SetSubtitlesVisible(false),
        EngineCommand::SetSubtitlesShown(false),
        // Another window may cover it.
        EngineCommand::SetSubtitlesPinned(false),
    ] {
        let mut h = Harness::listen(Policy::default());
        let mut echo = echo();
        text_alone_in_the_band(&mut h);
        h.command(EngineCommand::SetTranslationEnabled(true));
        h.command(gone);
        play(&mut h, &mut echo, &speech_then_silence(5));

        assert!(loudest(&h.heard()) > 0.2, "translation lost");
    }
}

#[test]
fn closing_the_band_gives_the_voice_back_in_the_settings_too() {
    let mut h = Harness::listen(Policy::default());
    text_alone_in_the_band(&mut h);
    h.command(EngineCommand::SetTextPanelOpen(true));
    h.command(EngineCommand::SetSubtitlesShown(false));
    let received = |h: &Harness| h.snapshot().settings.received_as;
    assert_eq!(received(&h), ReceivedAs::Text, "still read in the panel");
    h.command(EngineCommand::SetSubtitlesShown(true));
    h.command(EngineCommand::SetTextPanelOpen(false));
    h.command(EngineCommand::SetSubtitlesShown(false));
    assert_eq!(received(&h), ReceivedAs::VoiceAndText);
}

#[test]
fn the_band_settings_are_kept() {
    let mut h = Harness::listen(Policy::default());
    let band = h.snapshot().settings.subtitles;
    assert!(!band.shown && band.pinned && !band.own_words);
    h.command(EngineCommand::SetSubtitlesShown(true));
    h.command(EngineCommand::SetSubtitlesPinned(false));
    h.command(EngineCommand::SetSubtitlesOwnWords(true));
    let band = h.snapshot().settings.subtitles;
    assert!(band.shown && !band.pinned && band.own_words);
}

#[test]
fn the_delay_is_measured_with_text_alone() {
    let mut h = Harness::listen(Policy::default());
    let mut echo = echo();
    text_alone(&mut h);
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(&mut h, &mut echo, &speech_then_silence(5));

    assert!(h.events.iter().any(|e| matches!(
        e,
        EngineEvent::LatencyMeasured {
            direction: Direction::Inbound,
            ..
        }
    )));
}
