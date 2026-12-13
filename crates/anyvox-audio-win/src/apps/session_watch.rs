//! Notifications that the list of applications may have changed: a session
//! created on any playback endpoint, a session changing state (starting,
//! stopping, expiring) or disconnected, an endpoint added, removed, enabled
//! or made default. Held by a dedicated MTA thread, which registers again on
//! every endpoint and session whenever a session or an endpoint appears.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::notify::Notify;
use wasapi::{
    DeviceEventCallbacks, DeviceEventRegistration, Direction, EventCallbacks, EventRegistration,
};
use windows::Win32::Media::Audio::{
    IAudioSessionControl, IAudioSessionManager2, IAudioSessionNotification,
    IAudioSessionNotification_Impl,
};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::{Ref, implement};

use crate::com::join_mta;
use crate::devices::endpoints::enumerator;
use crate::error::device_error;

/// Callback shared between the owner, who replaces it, and the system
/// threads that call it.
pub(crate) type AppNotifySlot = Arc<Mutex<Notify>>;

/// What the watch thread is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// Register again on every endpoint and session.
    Rebuild,
    /// Unregister everything and end.
    Stop,
}

/// Watches sessions and endpoints until dropped.
pub(crate) struct SessionWatcher {
    requests: Sender<Request>,
    thread: Option<JoinHandle<()>>,
}

impl SessionWatcher {
    /// Starts watching; fails if the audio service is unusable.
    pub(crate) fn start(slot: AppNotifySlot) -> Result<Self, ErrorCode> {
        let (requests, incoming) = mpsc::channel::<Request>();
        let (reply, registered) = mpsc::sync_channel(1);
        let rebuild = requests.clone();
        let thread = thread::Builder::new()
            .name("anyvox-app-watch".into())
            .spawn(move || watch(&slot, &rebuild, &incoming, reply))
            .map_err(|_| ErrorCode::Internal)?;
        let mut watcher = Self {
            requests,
            thread: Some(thread),
        };
        match registered.recv() {
            Ok(Ok(())) => Ok(watcher),
            Ok(Err(code)) => {
                watcher.stop();
                Err(code)
            }
            Err(_) => {
                watcher.stop();
                Err(ErrorCode::Internal)
            }
        }
    }

    fn stop(&mut self) {
        let _ = self.requests.send(Request::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for SessionWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

impl fmt::Debug for SessionWatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionWatcher").finish_non_exhaustive()
    }
}

/// Body of the watch thread.
fn watch(
    slot: &AppNotifySlot,
    rebuild: &Sender<Request>,
    incoming: &Receiver<Request>,
    reply: SyncSender<Result<(), ErrorCode>>,
) {
    // First in, last out: every registration is released before the thread
    // leaves the MTA.
    let com = match join_mta() {
        Ok(guard) => guard,
        Err(code) => {
            let _ = reply.send(Err(code));
            return;
        }
    };
    let mut registrations = match Registrations::register(slot, rebuild) {
        Ok(registrations) => Some(registrations),
        Err(code) => {
            let _ = reply.send(Err(code));
            return;
        }
    };
    let _ = reply.send(Ok(()));
    while let Ok(Request::Rebuild) = incoming.recv() {
        // Coalesces a burst of events into one new registration.
        let stop = incoming.try_iter().any(|request| request == Request::Stop);
        if stop {
            break;
        }
        // The old registrations go first: never registered twice at once.
        drop(registrations.take());
        // The audio service may be gone: then nothing is watched any more,
        // and the list is still refreshed on demand.
        registrations = Registrations::register(slot, rebuild).ok();
    }
    drop(registrations);
    drop(com);
}

/// Everything registered at one time. Unregistered when dropped, on the
/// watch thread (never from a callback, as Windows requires).
struct Registrations {
    _endpoints: DeviceEventRegistration,
    managers: Vec<ManagerRegistration>,
    _sessions: Vec<EventRegistration>,
}

impl Registrations {
    fn register(slot: &AppNotifySlot, rebuild: &Sender<Request>) -> Result<Self, ErrorCode> {
        let enumerator = enumerator()?;
        let endpoints = enumerator
            .register_notification_callback(endpoint_callbacks(slot, rebuild))
            .map_err(|err| device_error(&err))?;
        let collection = enumerator
            .get_device_collection(Direction::Render)
            .map_err(|err| device_error(&err))?;
        let mut managers = Vec::new();
        let mut sessions = Vec::new();
        for device in &collection {
            let Ok(device) = device else { continue };
            if let Some(manager) =
                ManagerRegistration::register(device.as_immdevice(), slot, rebuild)
            {
                managers.push(manager);
            }
            let Ok(manager) = device.get_iaudiosessionmanager() else {
                continue;
            };
            let Ok(list) = manager.get_audiosessionenumerator() else {
                continue;
            };
            for session in list.into_iter().flatten() {
                if let Ok(registration) =
                    session.register_session_notification(session_callbacks(slot))
                {
                    sessions.push(registration);
                }
            }
        }
        Ok(Self {
            _endpoints: endpoints,
            managers,
            _sessions: sessions,
        })
    }
}

impl Drop for Registrations {
    fn drop(&mut self) {
        for manager in self.managers.drain(..) {
            manager.unregister();
        }
    }
}

/// Session creation notifications of one endpoint.
struct ManagerRegistration {
    manager: IAudioSessionManager2,
    listener: IAudioSessionNotification,
}

impl ManagerRegistration {
    fn register(
        device: &windows::Win32::Media::Audio::IMMDevice,
        slot: &AppNotifySlot,
        rebuild: &Sender<Request>,
    ) -> Option<Self> {
        // SAFETY: `device` is a live endpoint obtained on this thread; the
        // activated manager is owned here.
        let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }.ok()?;
        // Windows sends creation notifications only once the session list
        // has been read at least once on this manager.
        // SAFETY: `manager` is live; the enumerator it returns is dropped
        // right away.
        let _ = unsafe { manager.GetSessionEnumerator() }.ok()?;
        let listener: IAudioSessionNotification = SessionCreated {
            slot: Arc::clone(slot),
            rebuild: rebuild.clone(),
        }
        .into();
        // SAFETY: both interfaces are live; the listener is kept alive by
        // this registration until it is unregistered.
        unsafe { manager.RegisterSessionNotification(&listener) }.ok()?;
        Some(Self { manager, listener })
    }

    fn unregister(self) {
        // SAFETY: the listener was registered on this manager, from this
        // thread, and is unregistered once.
        let _ = unsafe { self.manager.UnregisterSessionNotification(&self.listener) };
    }
}

/// Listener for new sessions on one endpoint.
#[implement(IAudioSessionNotification)]
struct SessionCreated {
    slot: AppNotifySlot,
    rebuild: Sender<Request>,
}

impl IAudioSessionNotification_Impl for SessionCreated_Impl {
    fn OnSessionCreated(&self, _session: Ref<IAudioSessionControl>) -> windows::core::Result<()> {
        fire(&self.slot);
        let _ = self.rebuild.send(Request::Rebuild);
        Ok(())
    }
}

/// Calls the owner's callback. Cloned under the lock, called after it is
/// released: it never runs while the owner is blocked replacing it.
fn fire(slot: &AppNotifySlot) {
    let notify = slot.lock().ok().map(|notify| notify.clone());
    if let Some(notify) = notify {
        notify.notify();
    }
}

fn session_callbacks(slot: &AppNotifySlot) -> EventCallbacks {
    let mut callbacks = EventCallbacks::new();
    let on_state = Arc::clone(slot);
    callbacks.set_state_callback(move |_| fire(&on_state));
    let on_disconnect = Arc::clone(slot);
    callbacks.set_disconnected_callback(move |_| fire(&on_disconnect));
    callbacks
}

fn endpoint_callbacks(slot: &AppNotifySlot, rebuild: &Sender<Request>) -> DeviceEventCallbacks {
    let mut callbacks = DeviceEventCallbacks::new();
    let changed = |slot: &AppNotifySlot, rebuild: &Sender<Request>| {
        let slot = Arc::clone(slot);
        let rebuild = rebuild.clone();
        move || {
            fire(&slot);
            let _ = rebuild.send(Request::Rebuild);
        }
    };
    let on_state = changed(slot, rebuild);
    callbacks.set_device_state_callback(move |_, _| on_state());
    let on_added = changed(slot, rebuild);
    callbacks.set_device_added_callback(move |_| on_added());
    let on_removed = changed(slot, rebuild);
    callbacks.set_device_removed_callback(move |_| on_removed());
    let on_default = changed(slot, rebuild);
    callbacks.set_default_device_callback(move |_, _, _| on_default());
    callbacks
}
