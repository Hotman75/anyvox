//! Scheduling of what must keep up with the sound: audio threads are
//! registered with the Windows multimedia scheduler, so a busy computer
//! delays them last, and the process is brought back to a normal priority
//! if it was started below it (a background launcher hands its own down).
//!
//! Best effort: a refusal is logged and the sound goes on as before.
#![allow(unsafe_code)]

use std::fmt;
use std::marker::PhantomData;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::{TIMERR_NOERROR, timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, BELOW_NORMAL_PRIORITY_CLASS,
    GetCurrentProcess, GetPriorityClass, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
    ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
};
use windows::core::w;

/// Timer step asked for while the engine runs, in milliseconds: the default
/// one (about 15 ms) is longer than an audio block.
const TIMER_STEP_MS: u32 = 1;

/// Registration of the current thread as an audio one, undone when dropped
/// (on the same thread).
pub(crate) struct AudioThread {
    task: Option<HANDLE>,
    /// The registration belongs to the thread that made it.
    _not_send: PhantomData<*const ()>,
}

impl AudioThread {
    /// Registers the current thread.
    pub(crate) fn enter() -> Self {
        let mut index = 0;
        // SAFETY: the task name is a static string and `index` outlives the
        // call; the handle is given back once, in `drop`.
        let task = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut index) };
        if let Err(error) = &task {
            log::warn!("audio: thread priority refused ({:#x})", error.code().0);
        }
        Self {
            task: task.ok(),
            _not_send: PhantomData,
        }
    }
}

impl Drop for AudioThread {
    fn drop(&mut self) {
        if let Some(task) = self.task {
            // SAFETY: handle obtained by this same thread (the guard is not
            // `Send`), reverted once.
            let _ = unsafe { AvRevertMmThreadCharacteristics(task) };
        }
    }
}

/// What the engine's thread holds while it runs: audio priority and a timer
/// precise enough for its 10 ms cadence. See [`engine_thread`].
pub struct EngineThread {
    _audio: AudioThread,
    fine_timer: bool,
}

/// To call on the engine's thread, before it starts processing; keep the
/// result until that thread ends.
pub fn engine_thread() -> EngineThread {
    // SAFETY: no pointer involved; a success is balanced in `drop`.
    let fine_timer = unsafe { timeBeginPeriod(TIMER_STEP_MS) } == TIMERR_NOERROR;
    EngineThread {
        _audio: AudioThread::enter(),
        fine_timer,
    }
}

impl Drop for EngineThread {
    fn drop(&mut self) {
        if self.fine_timer {
            // SAFETY: balances the successful `timeBeginPeriod`.
            let _ = unsafe { timeEndPeriod(TIMER_STEP_MS) };
        }
    }
}

impl fmt::Debug for EngineThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EngineThread")
            .field("fine_timer", &self.fine_timer)
            .finish_non_exhaustive()
    }
}

/// Brings this process back to a normal priority if it runs below it, and
/// asks Windows not to slow it down, nor coarsen its timers, while its
/// windows are hidden. A higher priority is left alone.
pub fn keep_process_responsive() {
    // SAFETY: the pseudo-handle of the current process is always valid.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: same handle.
    let class = unsafe { GetPriorityClass(process) };
    if class == BELOW_NORMAL_PRIORITY_CLASS.0 || class == IDLE_PRIORITY_CLASS.0 {
        // SAFETY: same handle.
        match unsafe { SetPriorityClass(process, NORMAL_PRIORITY_CLASS) } {
            Ok(()) => log::info!("process priority raised to normal"),
            Err(error) => log::warn!("process priority refused ({:#x})", error.code().0),
        }
    }
    // Controlled and cleared: both kinds of throttling are off.
    let throttling = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        StateMask: 0,
    };
    // SAFETY: the pointer and the size describe `throttling`, which outlives
    // the call.
    let set = unsafe {
        SetProcessInformation(
            process,
            ProcessPowerThrottling,
            (&raw const throttling).cast(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    if let Err(error) = set {
        log::debug!("power throttling unchanged ({:#x})", error.code().0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_registers_more_than_once_and_leaves() {
        drop(AudioThread::enter());
        drop(AudioThread::enter());
    }

    #[test]
    fn the_engine_thread_gets_a_fine_timer() {
        assert!(engine_thread().fine_timer);
    }

    #[test]
    fn the_process_is_not_left_below_normal() {
        keep_process_responsive();
        // SAFETY: the pseudo-handle of the current process is always valid.
        let class = unsafe { GetPriorityClass(GetCurrentProcess()) };
        assert_ne!(class, BELOW_NORMAL_PRIORITY_CLASS.0);
        assert_ne!(class, IDLE_PRIORITY_CLASS.0);
    }
}
