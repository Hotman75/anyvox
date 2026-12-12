//! Device catalog and virtual microphone on a machine with VB-Cable
//! installed (the development VM). Ignored by default: run with
//! `cargo test -p anyvox-audio-win -- --ignored`.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyvox_audio_win::{VbCableVirtualMic, WasapiDeviceCatalog};
use anyvox_core::ports::devices::{DeviceCatalog, DeviceFlow, DeviceKind};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::virtual_mic::{VirtualMic, VirtualMicStatus};

#[test]
#[ignore = "needs real audio endpoints"]
fn lists_endpoints_with_one_default_per_flow() {
    let catalog = WasapiDeviceCatalog::new().expect("audio service");
    for flow in [DeviceFlow::Capture, DeviceFlow::Render] {
        let devices = catalog.list(flow).expect("list");
        assert!(!devices.is_empty(), "no {flow:?} endpoint");
        let ids: HashSet<_> = devices.iter().map(|d| d.id.clone()).collect();
        assert_eq!(ids.len(), devices.len(), "duplicate ids");
        assert!(devices.iter().all(|d| d.flow == flow && !d.name.is_empty()));

        let defaults: Vec<_> = devices.iter().filter(|d| d.is_default).collect();
        assert!(defaults.len() <= 1);
        let default = catalog.default_device(flow).expect("default");
        assert_eq!(default.as_ref(), defaults.first().map(|d| &d.id));
    }
}

#[test]
#[ignore = "needs VB-Cable"]
fn cable_is_detected_and_never_physical() {
    let catalog = WasapiDeviceCatalog::new().expect("audio service");
    let mic = VbCableVirtualMic::new();
    let VirtualMicStatus::Ready {
        render_device,
        is_default_microphone,
    } = mic.status().expect("status")
    else {
        panic!("VB-Cable not detected");
    };
    let capture_device = mic.capture_device().expect("capture end").expect("present");

    let renders = catalog.list(DeviceFlow::Render).expect("list");
    let render = renders
        .iter()
        .find(|d| d.id == render_device)
        .expect("listed");
    assert_eq!(render.kind, DeviceKind::Virtual);

    let captures = catalog.list(DeviceFlow::Capture).expect("list");
    let capture = captures
        .iter()
        .find(|d| d.id == capture_device)
        .expect("listed");
    assert_eq!(capture.kind, DeviceKind::Virtual);

    if capture.is_default {
        assert!(is_default_microphone, "cable is the default microphone");
    }
}

#[test]
#[ignore = "needs real audio endpoints"]
fn change_notify_can_be_replaced() {
    let catalog = WasapiDeviceCatalog::new().expect("audio service");
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    catalog.set_change_notify(Notify::new(move || {
        seen.fetch_add(1, Ordering::Relaxed);
    }));
    catalog.set_change_notify(Notify::noop());
    drop(catalog);
    // Nothing changed on the system: the callback was not called.
    assert_eq!(count.load(Ordering::Relaxed), 0);
}
