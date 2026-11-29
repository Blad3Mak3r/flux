use std::ffi::c_void;
use std::mem::{MaybeUninit, size_of};
use std::ptr::{null, null_mut};

use windows_sys::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};

/// The PDH query is exclusively owned and used by the watch thread. Handles are kept as integers
/// so the sampler can move to that thread without claiming that arbitrary raw pointers are safe.
pub(super) struct Sampler {
    query: usize,
    counter: usize,
}

impl Sampler {
    pub(super) fn new() -> Option<Self> {
        let mut query: PDH_HQUERY = null_mut();
        let mut counter: PDH_HCOUNTER = null_mut();
        let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0"
            .encode_utf16()
            .collect();
        // SAFETY: PDH writes the two handles to valid out-pointers; the path is NUL-terminated and
        // stays alive for the call. A failed setup closes the query before returning.
        unsafe {
            if PdhOpenQueryW(null(), 0, &mut query) != 0 {
                return None;
            }
            if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0
                || PdhCollectQueryData(query) != 0
            {
                PdhCloseQuery(query);
                return None;
            }
        }
        Some(Self {
            query: query as usize,
            counter: counter as usize,
        })
    }

    pub(super) fn sample(&mut self) -> Option<f32> {
        let query = self.query as *mut c_void;
        let counter = self.counter as *mut c_void;
        // SAFETY: both handles belong to this sampler and only this watch thread uses them.
        if unsafe { PdhCollectQueryData(query) } != 0 {
            return None;
        }
        let mut bytes = 0;
        let mut count = 0;
        // SAFETY: a null buffer asks PDH for the required byte count.
        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                null_mut(),
            )
        };
        if status != PDH_MORE_DATA || bytes == 0 || count == 0 {
            return None;
        }
        let slots = (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
        let mut buffer = vec![MaybeUninit::<PDH_FMT_COUNTERVALUE_ITEM_W>::uninit(); slots];
        // SAFETY: `buffer` is aligned for the item type and has at least `bytes` bytes. PDH writes
        // `count` complete items followed by their names into that storage.
        if unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                buffer.as_mut_ptr().cast(),
            )
        } != 0
        {
            return None;
        }
        let count = count as usize;
        if count > buffer.len() {
            return None;
        }
        // Task Manager's overall GPU reading is the busiest engine, not the sum of engines (which
        // can exceed 100%). PDH does not expose a stable adapter identity through this counter.
        (0..count)
            .filter_map(|at| {
                // SAFETY: PDH initialized the first `count` entries above.
                let item = unsafe { buffer[at].assume_init_ref() };
                matches!(
                    item.FmtValue.CStatus,
                    PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA
                )
                // SAFETY: `PDH_FMT_DOUBLE` selects the double member of the value union.
                .then(|| unsafe { item.FmtValue.Anonymous.doubleValue as f32 })
            })
            .filter(|value| value.is_finite())
            .reduce(f32::max)
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        // SAFETY: the handle is valid until this sole owner drops it.
        unsafe { PdhCloseQuery(self.query as *mut c_void) };
    }
}
