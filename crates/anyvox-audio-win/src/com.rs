//! COM apartment: every thread that touches WASAPI joins the multithreaded
//! apartment (MTA) and leaves it when done.
#![allow(unsafe_code)]

use std::fmt;
use std::marker::PhantomData;
use std::thread;

use anyvox_core::error::ErrorCode;

/// Membership of the current thread in the MTA, left when dropped.
///
/// Create it first on the thread and let it drop last: every COM object of
/// the thread must be gone before it does. It stays on its thread.
pub(crate) struct MtaGuard {
    /// `CoUninitialize` must run on the thread that initialised COM.
    _not_send: PhantomData<*const ()>,
}

impl Drop for MtaGuard {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after a successful (S_OK or S_FALSE)
        // `CoInitializeEx` on this same thread (it is neither `Send` nor
        // `Sync`), and is dropped once, after the COM objects of the thread.
        unsafe { wasapi::deinitialize() };
    }
}

impl fmt::Debug for MtaGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MtaGuard")
    }
}

/// Joins the MTA on the current thread until the returned guard drops.
/// Joining twice is harmless: each success is balanced by its own guard.
pub(crate) fn join_mta() -> Result<MtaGuard, ErrorCode> {
    // S_OK and S_FALSE (already joined) are both successes, and both need
    // balancing; a failure (other apartment) needs none.
    if wasapi::initialize_mta().is_ok() {
        Ok(MtaGuard {
            _not_send: PhantomData,
        })
    } else {
        Err(ErrorCode::Internal)
    }
}

/// Runs `job` on a short-lived MTA thread and waits for it.
///
/// Callers may live in any apartment (the window's main thread is
/// single-threaded), so device queries never run on the caller's thread.
/// `job` must not return COM objects: the thread leaves the MTA after it.
pub(crate) fn on_mta_thread<T: Send>(
    job: impl FnOnce() -> Result<T, ErrorCode> + Send,
) -> Result<T, ErrorCode> {
    thread::scope(|scope| {
        let worker = thread::Builder::new()
            .name("anyvox-audio-query".into())
            .spawn_scoped(scope, || {
                let _com = join_mta()?;
                job()
            })
            .map_err(|_| ErrorCode::Internal)?;
        worker.join().unwrap_or(Err(ErrorCode::Internal))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_twice_and_leaves_in_order() {
        let outer = join_mta().expect("joins the MTA");
        let inner = join_mta().expect("joins again");
        drop(inner);
        drop(outer);
        // Balanced: joining again still works.
        drop(join_mta().expect("joins after leaving"));
    }

    #[test]
    fn runs_a_job_on_an_mta_thread() {
        assert_eq!(on_mta_thread(|| Ok(7)), Ok(7));
        assert_eq!(
            on_mta_thread::<()>(|| Err(ErrorCode::DeviceNotFound)),
            Err(ErrorCode::DeviceNotFound)
        );
    }
}
