//! Endpoint identifiers are the same from one launch to the next: this test
//! starts its own binary again as a second process and compares the lists.
//! Ignored by default: run with `cargo test -p anyvox-audio-win -- --ignored`.

use std::path::PathBuf;
use std::process::Command;

use anyvox_audio_win::WasapiDeviceCatalog;
use anyvox_core::ports::devices::{DeviceCatalog, DeviceFlow};

const DUMP_VAR: &str = "ANYVOX_TEST_ID_DUMP";

fn ids() -> Vec<String> {
    let catalog = WasapiDeviceCatalog::new().expect("audio service");
    let mut ids: Vec<String> = [DeviceFlow::Capture, DeviceFlow::Render]
        .into_iter()
        .flat_map(|flow| catalog.list(flow).expect("list"))
        .map(|device| format!("{:?} {}", device.flow, device.id))
        .collect();
    ids.sort();
    ids
}

/// Run by the test below in a second process; does nothing on its own.
#[test]
#[ignore = "helper started by ids_are_stable_across_launches"]
fn dump_ids_for_parent() {
    if let Some(path) = std::env::var_os(DUMP_VAR) {
        std::fs::write(path, ids().join("\n")).expect("write ids");
    }
}

#[test]
#[ignore = "needs real audio endpoints"]
fn ids_are_stable_across_launches() {
    let here = ids();
    assert!(!here.is_empty());

    let dump: PathBuf = std::env::temp_dir().join(format!("anyvox-ids-{}.txt", std::process::id()));
    let status = Command::new(std::env::current_exe().expect("test binary"))
        .args(["--exact", "dump_ids_for_parent", "--ignored", "--quiet"])
        .env(DUMP_VAR, &dump)
        .status()
        .expect("second launch");
    assert!(status.success());
    let there = std::fs::read_to_string(&dump).expect("ids from second launch");
    let _ = std::fs::remove_file(&dump);

    assert_eq!(here.join("\n"), there);
}
