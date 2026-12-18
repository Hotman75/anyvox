//! The uninstaller deletes Anyvox's data when asked to: it must know every
//! file and credential this crate writes.

use anyvox_store::paths::DataDir;
use anyvox_store::secrets::{PAID_SUFFIX, PRODUCTION_TARGET};

const HOOKS: &str = include_str!("../../../apps/desktop/src-tauri/installer/hooks.nsh");

#[test]
fn the_uninstaller_knows_every_data_file() {
    let dir = DataDir::at("Anyvox");
    for path in [
        dir.settings_path(),
        dir.usage_path(),
        dir.volume_restore_path(),
        dir.window_places_path(),
        dir.language_catalog_path(),
        dir.model_path(),
    ] {
        let name = path.file_name().unwrap().to_str().unwrap();
        let line = format!(r#"Delete "${{ANYVOX_DATA}}\{name}*""#);
        assert!(HOOKS.contains(&line), "{name}");
    }
}

#[test]
fn the_uninstaller_knows_the_files_of_voice_separation() {
    let pinned: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/separation.json")).unwrap();
    let folder = DataDir::at("Anyvox").separation_path();
    let folder = folder.file_name().unwrap().to_str().unwrap();
    let pinned = ["runtime", "prints"].map(|file| pinned[file]["file"].as_str().unwrap());
    // Left by earlier versions, which told two voices apart.
    let former = ["two-voices.onnx"];
    for name in pinned.into_iter().chain(former) {
        let line = format!(r#"Delete "${{ANYVOX_DATA}}\{folder}\{name}*""#);
        assert!(HOOKS.contains(&line), "{name}");
    }
    assert!(HOOKS.contains(&format!(r#"RMDir "${{ANYVOX_DATA}}\{folder}""#)));
}

#[test]
fn the_uninstaller_knows_both_keys() {
    let target = format!(r#"!define ANYVOX_CREDENTIAL "{PRODUCTION_TARGET}""#);
    assert!(HOOKS.contains(&target));
    assert!(HOOKS.contains(r#"w "${ANYVOX_CREDENTIAL}", i 1"#));
    let paid = format!(r#"w "${{ANYVOX_CREDENTIAL}}{PAID_SUFFIX}", i 1"#);
    assert!(HOOKS.contains(&paid));
}
