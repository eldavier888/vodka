//! Pieces of upstream v0.7.6's list/thin.rs that the rest of upstream's
//! v0.7.6 code calls (pipeline workers' priority inheritance, the
//! DirectStorage and detile queues), kept apart because this fork keeps
//! v0.7.2's thin.rs scheduler (upstream #2301). Upstream's streaming-pressure
//! shedding (`LARP_THIN_STREAM_YIELD`, off by default there) lives in its
//! thin.rs scheduler and is not part of this fork: the calls that feed it are
//! kept, and do nothing here.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Called by thread placement before the first title list. Upstream's
/// thin.rs sizes its streaming-pressure shedding by it; this fork's does not.
pub fn set_stream_topology(physical: usize, background: usize) {
    let _ = (physical, background);
}

/// Called with the DirectStorage scheduler locked. Upstream publishes the
/// queue to its thin.rs shedding when `LARP_THIN_STREAM_YIELD` is on; this
/// fork's thin.rs has none, so the switch is always off here (and with it the
/// reader's urgent boost that the switch also gates).
pub fn update_dstorage_pressure(
    waiting: usize,
    oldest: Option<std::time::Instant>,
    urgent: bool,
) -> bool {
    let _ = (waiting, oldest, urgent);
    false
}

/// A queued detile job's marker (upstream counts them for its shedding).
pub(crate) struct DetileQueued;

impl DetileQueued {
    pub(crate) fn new() -> Self {
        Self
    }
}

#[inline]
pub(crate) fn pack_owner(slot: usize, epoch: u64) -> u64 {
    if slot >= 255 {
        return 0;
    }
    ((slot as u64) + 1) | (epoch << 8)
}

#[inline]
pub(crate) fn unpack_owner(packed: u64) -> Option<(usize, u64)> {
    let tag = (packed & 0xff) as usize;
    if tag == 0 {
        return None;
    }
    Some((tag - 1, packed >> 8))
}

#[cfg(windows)]
fn duplicate_current_thread_handle() -> usize {
    use windows_sys::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThread, THREAD_SET_INFORMATION,
    };
    let mut handle: HANDLE = std::ptr::null_mut();
    // SAFETY: pseudo-handles refer to the current process/thread. The slot
    // owns the duplicate until the worker registration drops.
    let ok = unsafe {
        let proc = GetCurrentProcess();
        DuplicateHandle(
            proc,
            GetCurrentThread(),
            proc,
            &raw mut handle,
            THREAD_SET_INFORMATION,
            0,
            0,
        )
    };
    if ok != 0 {
        return handle as usize;
    }
    let ok = unsafe {
        let proc = GetCurrentProcess();
        DuplicateHandle(
            proc,
            GetCurrentThread(),
            proc,
            &raw mut handle,
            0,
            0,
            DUPLICATE_SAME_ACCESS,
        )
    };
    if ok != 0 { handle as usize } else { 0 }
}

#[cfg(not(windows))]
fn duplicate_current_thread_handle() -> usize {
    0
}

pub(crate) struct WorkerRegistration<'a>(&'a WorkerSlot);

impl Drop for WorkerRegistration<'_> {
    fn drop(&mut self) {
        // Serialize removal with external SetThreadPriority calls. No stale
        // waiter can reach a closed (possibly recycled) handle.
        let handle = std::mem::take(&mut held(&self.0.ctrl).handle);
        #[cfg(windows)]
        if handle != 0 {
            // SAFETY: this is the unique duplicate removed from the slot.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(handle as _) };
        }
    }
}

struct WorkerCtrl {
    handle: usize,
    boosted: bool,
}

/// Per-worker priority-inheritance slot.
///
/// `epoch` is even while the worker is between recordings and odd while it is
/// translating one. External callers (`submitted()`, `Recording::wait()`) can
/// safely raise a preempted worker mid-chunk by matching its active odd `epoch`,
/// using Dekker `SeqCst` ordering so a finishing worker cannot miss the boost.
#[repr(align(64))]
pub(crate) struct WorkerSlot {
    epoch: AtomicU64,
    boosted: AtomicBool,
    ctrl: Mutex<WorkerCtrl>,
}

impl WorkerSlot {
    pub(crate) const fn new() -> Self {
        Self {
            epoch: AtomicU64::new(0),
            boosted: AtomicBool::new(false),
            ctrl: Mutex::new(WorkerCtrl {
                handle: 0,
                boosted: false,
            }),
        }
    }

    pub(crate) fn register_current_thread(&self) -> WorkerRegistration<'_> {
        let mut ctrl = held(&self.ctrl);
        debug_assert_eq!(ctrl.handle, 0);
        ctrl.handle = duplicate_current_thread_handle();
        WorkerRegistration(self)
    }

    #[inline]
    pub(crate) fn is_boosted(&self) -> bool {
        // After end_recording(), even the gate before dropping READY must
        // participate in the booster's SeqCst ordering.
        self.boosted.load(SeqCst)
    }

    // A requested compile starts at NORMAL. An earlier waiter may already
    // have raised it while the worker was leaving the queue lock.
    pub(crate) fn if_unboosted(&self, run: impl FnOnce()) {
        let ctrl = held(&self.ctrl);
        if !ctrl.boosted {
            run();
        }
    }

    pub(crate) fn begin_recording(&self) -> u64 {
        self.epoch.fetch_add(1, SeqCst) + 1
    }

    pub(crate) fn end_recording(&self) {
        self.epoch.fetch_add(1, SeqCst);
    }

    pub(crate) fn boost_if_epoch_with(
        &self,
        ep: u64,
        is_self: bool,
        set_prio: impl FnOnce(usize, bool, bool) -> bool,
    ) -> bool {
        if ep & 1 == 0 || self.epoch.load(Acquire) != ep || self.boosted.load(Acquire) {
            return false;
        }
        let mut ctrl = held(&self.ctrl);
        if ctrl.boosted || self.epoch.load(SeqCst) != ep {
            return false;
        }
        // Publish `boosted` before re-checking `epoch` (Dekker ordering): if
        // the worker finishes `ep` after this point, its subsequent `ensure_normal`
        // observes the boost and attempts to restore NORMAL once this lock drops.
        self.boosted.store(true, SeqCst);
        if self.epoch.load(SeqCst) != ep {
            self.boosted.store(false, Release);
            return false;
        }
        if set_prio(ctrl.handle, is_self, true) {
            ctrl.boosted = true;
            true
        } else {
            self.boosted.store(false, Release);
            false
        }
    }

    pub(crate) fn ensure_normal_with(
        &self,
        mut set_prio: impl FnMut(usize, bool, bool) -> bool,
    ) -> bool {
        if !self.is_boosted() {
            return false;
        }
        let mut ctrl = held(&self.ctrl);
        if !ctrl.boosted {
            self.boosted.store(false, Release);
            return false;
        }
        // Only this worker restores its own priority. A zero handle selects
        // GetCurrentThread, also used directly when duplication failed.
        let restored =
            set_prio(ctrl.handle, true, false) || (ctrl.handle != 0 && set_prio(0, true, false));
        if !restored {
            // Keep the boost recorded for a later work cycle. The idle path
            // must still park even if the OS keeps rejecting both handles.
            drop(ctrl);
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| tracing::warn!("could not restore worker priority"));
            return false;
        }
        ctrl.boosted = false;
        self.boosted.store(false, Release);
        true
    }
}
