//! Every application permission a window is granted (`allow-…`, not a
//! plugin's `core:…` or `opener:…`) names a command declared in
//! [`COMMANDS`]: a grant left behind by a removed command, or a typo, fails
//! here rather than at start-up.

use std::fs;
use std::path::Path;

use anyvox_desktop::command_names::COMMANDS;
use serde_json::Value;

/// Application permissions granted in `capabilities/*.json`, with their file.
fn granted() -> Vec<(String, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    let mut found = Vec::new();
    for entry in fs::read_dir(&folder).expect("capabilities folder") {
        let path = entry.expect("entry").path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("readable capability");
        let capability: Value = serde_json::from_str(&text).expect("valid JSON");
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let permissions = capability["permissions"]
            .as_array()
            .expect("a permissions list");
        for permission in permissions {
            // A permission with a scope is an object naming it.
            let name = permission
                .as_str()
                .or_else(|| permission["identifier"].as_str())
                .expect("a permission name");
            if !name.contains(':') {
                found.push((file.clone(), name.to_owned()));
            }
        }
    }
    found
}

#[test]
fn every_granted_permission_names_a_declared_command() {
    let granted = granted();
    assert!(!granted.is_empty(), "no application permission found");
    for (file, permission) in granted {
        let command = permission
            .strip_prefix("allow-")
            .unwrap_or_else(|| panic!("{file}: unexpected permission {permission}"))
            .replace('-', "_");
        assert!(
            COMMANDS.contains(&command.as_str()),
            "{file}: {permission} names no declared command"
        );
    }
}

#[test]
fn declared_commands_are_unique() {
    for (index, command) in COMMANDS.iter().enumerate() {
        assert!(
            !COMMANDS[index + 1..].contains(command),
            "{command} declared twice"
        );
    }
}

/// Every permission (plugins' included) of each capability file.
fn all_permissions(file: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("capabilities")
        .join(file);
    let text = fs::read_to_string(path).expect("readable capability");
    let capability: Value = serde_json::from_str(&text).expect("valid JSON");
    capability["permissions"]
        .as_array()
        .expect("a permissions list")
        .iter()
        .map(|p| {
            p.as_str()
                .or_else(|| p["identifier"].as_str())
                .expect("a permission name")
                .to_owned()
        })
        .collect()
}

const FILES: [&str; 4] = [
    "default.json",
    "bubble.json",
    "subtitles.json",
    "typed.json",
];

/// Asserts that each of `commands` is granted in `owner` and nowhere else.
fn granted_only_in(owner: &str, commands: &[&str]) {
    for command in commands {
        for file in FILES {
            let granted = all_permissions(file).iter().any(|p| p == command);
            assert_eq!(granted, file == owner, "{file}: {command}");
        }
    }
}

#[test]
fn only_the_main_window_sets_the_speak_mode_up() {
    granted_only_in(
        "default.json",
        &[
            "allow-set-speak-output",
            "allow-set-speak-playback",
            "allow-set-speak-echo-guard",
        ],
    );
}

#[test]
fn only_the_main_window_handles_the_recording() {
    granted_only_in(
        "default.json",
        &[
            "allow-save-recording",
            "allow-discard-recording",
            "allow-open-recording-folder",
        ],
    );
}

#[test]
fn only_the_main_window_tells_a_refused_start() {
    granted_only_in("default.json", &["allow-take-start-refusal"]);
}

#[test]
fn only_the_main_window_puts_the_walkthrough_off() {
    granted_only_in(
        "default.json",
        &["allow-onboarding-entry", "allow-postpone-onboarding"],
    );
}

#[test]
fn only_the_main_window_sets_what_closing_does() {
    granted_only_in("default.json", &["allow-set-close-action"]);
}

#[test]
fn only_the_main_window_sets_voices_spending_start_and_shortcut() {
    granted_only_in(
        "default.json",
        &[
            "allow-voice-list",
            "allow-set-voice",
            "allow-set-favorite-voices",
            "allow-play-voice-preview",
            "allow-stop-voice-preview",
            "allow-set-monthly-cap",
            "allow-set-daily-cap",
            "allow-set-stop-at-cap",
            "allow-set-notify-spending",
            "allow-set-start-mode",
            "allow-set-toggle-shortcut",
            "allow-toggle-shortcut-problem",
            "allow-suspend-toggle-shortcut",
            "allow-set-typed-shortcut",
            "allow-typed-shortcut-problem",
        ],
    );
}

#[test]
fn only_the_main_window_finishes_and_leaves_its_try_my_voice() {
    granted_only_in(
        "default.json",
        &["allow-finish-try-voice", "allow-leave-try-voice"],
    );
}

#[test]
fn no_window_is_granted_the_dialog_file_notification_shortcut_or_updater_plugins() {
    for file in FILES {
        for permission in all_permissions(file) {
            assert!(
                ![
                    "dialog:",
                    "fs:",
                    "notification:",
                    "global-shortcut:",
                    "updater:"
                ]
                .iter()
                .any(|plugin| permission.starts_with(plugin)),
                "{file}: {permission}"
            );
        }
    }
}

#[test]
fn the_bubble_switches_mode_call_scope_languages_and_subtitles() {
    let bubble = all_permissions("bubble.json");
    for command in [
        "allow-set-mode",
        "allow-set-call-scope",
        "allow-set-languages",
        "allow-set-favorite-languages",
        "allow-fit-bubble",
        "allow-bubble-room",
        "allow-set-received-as",
        "allow-set-subtitles-shown",
    ] {
        assert!(bubble.iter().any(|p| p == command), "bubble: {command}");
    }
}

#[test]
fn the_look_of_the_bubble_is_chosen_in_the_main_window() {
    granted_only_in("default.json", &["allow-set-bubble-style"]);
}

#[test]
fn the_direction_switch_is_gone() {
    assert!(!COMMANDS.contains(&"set_direction_enabled"));
    assert!(!COMMANDS.contains(&"set_listen_volume"));
}

#[test]
fn updates_are_chosen_and_put_off_in_the_main_window() {
    granted_only_in("default.json", &["allow-set-check-updates"]);
    granted_only_in("default.json", &["allow-postpone-update"]);
}

#[test]
fn only_the_main_window_tells_and_installs_an_update() {
    for command in ["allow-update-status", "allow-install-update"] {
        for file in FILES {
            let granted = all_permissions(file).iter().any(|p| p == command);
            assert_eq!(granted, file == "default.json", "{file}: {command}");
        }
    }
}

#[test]
fn only_the_main_window_sets_the_cable_up() {
    for command in [
        "allow-open-cable-page",
        "allow-cable-setup-status",
        "allow-install-cable",
    ] {
        for file in FILES {
            let granted = all_permissions(file).iter().any(|p| p == command);
            assert_eq!(granted, file == "default.json", "{file}: {command}");
        }
    }
}

#[test]
fn the_usage_reset_is_closed_where_it_is_told() {
    for file in FILES {
        let granted = all_permissions(file)
            .iter()
            .any(|p| p == "allow-dismiss-usage-reset");
        assert_eq!(granted, file == "default.json", "{file}");
    }
}

#[test]
fn the_subtitles_only_read_the_text_move_pin_and_close() {
    assert_eq!(
        all_permissions("subtitles.json"),
        [
            "core:event:allow-listen",
            "core:event:allow-unlisten",
            "core:window:allow-start-dragging",
            "allow-get-snapshot",
            "allow-text-lines",
            "allow-set-subtitles-pinned",
            "allow-set-subtitles-shown",
        ]
    );
}

#[test]
fn the_typed_translation_only_translates_moves_pins_and_closes() {
    assert_eq!(
        all_permissions("typed.json"),
        [
            "core:event:allow-listen",
            "core:event:allow-unlisten",
            "core:window:allow-start-dragging",
            "allow-get-snapshot",
            "allow-translate-typed-text",
            "allow-set-typed-pinned",
            "allow-close-typed-window",
        ]
    );
}

#[test]
fn the_bubble_does_not_read_the_text() {
    assert!(
        !all_permissions("bubble.json")
            .iter()
            .any(|p| p == "allow-text-lines" || p == "allow-translate-typed-text")
    );
}
