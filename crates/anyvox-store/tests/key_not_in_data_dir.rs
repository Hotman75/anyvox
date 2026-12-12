//! J1-14: after saving the key, the settings and the usage totals, no file of
//! the data folder contains the key, in any common encoding.

#[allow(dead_code)] // each test binary uses part of the helpers
mod common;

use std::path::Path;
use std::time::Duration;

use anyvox_core::config::settings::Settings;
use anyvox_core::metrics::usage::UsageTotals;
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};
use anyvox_core::ports::settings_store::SettingsStore;
use anyvox_core::ports::usage_store::{UsageRecord, UsageStore};
use anyvox_store::{JsonSettingsStore, JsonUsageStore};
use common::{TestCredential, TestDataDir};

const KEY: &str = "test-key-MustNeverReachDisk-7f3a9c";

#[test]
fn key_is_never_written_to_the_data_folder() {
    let cred = TestCredential::new("not-on-disk");
    let data = TestDataDir::new("not-on-disk");

    cred.store.save_api_key(&ApiKey::new(KEY).unwrap()).unwrap();
    JsonSettingsStore::new(&data.dir)
        .save(&Settings::default())
        .unwrap();
    JsonUsageStore::new(&data.dir)
        .save(&UsageRecord {
            date: LocalDate::new(2026, 12, 12).unwrap(),
            today: UsageTotals {
                sent_audio: Duration::from_secs(1),
                ..UsageTotals::default()
            },
            month: UsageTotals::default(),
        })
        .unwrap();

    let files = files_under(data.dir.root());
    assert!(files.len() >= 2, "settings and usage files were written");
    let utf8 = KEY.as_bytes().to_vec();
    let utf16: Vec<u8> = KEY.encode_utf16().flat_map(u16::to_le_bytes).collect();
    for file in &files {
        let bytes = std::fs::read(file).unwrap();
        for needle in [&utf8, &utf16] {
            assert!(
                !bytes.windows(needle.len()).any(|w| w == needle.as_slice()),
                "key found in {}",
                file.display()
            );
        }
    }

    // The key is still in the credential store.
    assert_eq!(cred.store.load_api_key().unwrap().unwrap().expose(), KEY);
}

fn files_under(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            found.push(path);
        }
    }
    found
}
