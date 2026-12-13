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
