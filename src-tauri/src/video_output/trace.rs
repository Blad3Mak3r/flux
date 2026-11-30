//! Where a monitor thread's time goes, counted on the thread that renders (each stream renders
//! synchronously on its own), so `vj_frames_watch` can log it. Diagnostics only.

use std::cell::RefCell;
use std::time::Duration;

/// What one monitor thread did since [`take`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MonitorTrace {
    /// Time spent waiting for the monitor or preview lock.
    pub lock_wait: Duration,
    /// Pictures served from the fresh-picture cache.
    pub cached: u32,
    /// Pictures that came from the GPU readback.
    pub gpu: u32,
    /// Pictures from the CPU composite.
    pub cpu: u32,
}

thread_local! {
    static TRACE: RefCell<MonitorTrace> = RefCell::new(MonitorTrace::default());
}

/// Adds the time spent acquiring a lock.
pub(super) fn lock_waited(wait: Duration) {
    TRACE.with_borrow_mut(|trace| trace.lock_wait += wait);
}

/// Counts a picture served from the cache.
pub(super) fn cached() {
    TRACE.with_borrow_mut(|trace| trace.cached += 1);
}

/// Counts a picture drawn on the GPU.
pub(super) fn gpu() {
    TRACE.with_borrow_mut(|trace| trace.gpu += 1);
}

/// Counts a picture drawn on the CPU.
pub(super) fn cpu() {
    TRACE.with_borrow_mut(|trace| trace.cpu += 1);
}

/// Returns this thread's counters and resets them.
pub(crate) fn take() -> MonitorTrace {
    TRACE.with_borrow_mut(std::mem::take)
}
