//! Windows performance counters. English names are used throughout because
//! localized ones change with the display language.
use std::{ptr, slice};
use windows_sys::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
};

/// PDH_FMT_NOCAP100 from pdh.h, absent from the bindings.
const NO_CAP: u32 = 0x8000;

pub struct Query(PDH_HQUERY);

#[derive(Clone, Copy)]
pub struct Counter(PDH_HCOUNTER);

impl Query {
    pub fn open() -> Option<Self> {
        let mut query = ptr::null_mut();
        // SAFETY: `query` receives a handle that Drop closes.
        (unsafe { PdhOpenQueryW(ptr::null(), 0, &mut query) } == 0).then_some(Self(query))
    }

    pub fn add(&self, path: &str) -> Option<Counter> {
        let path: Vec<_> = path.encode_utf16().chain([0]).collect();
        let mut counter = ptr::null_mut();
        // SAFETY: the path is NUL terminated and the query is open.
        let status = unsafe { PdhAddEnglishCounterW(self.0, path.as_ptr(), 0, &mut counter) };
        (status == 0).then_some(Counter(counter))
    }

    pub fn collect(&self) {
        // SAFETY: the query is open. Failures surface when values are read.
        unsafe { PdhCollectQueryData(self.0) };
    }

    /// `None` until a rate counter has two samples.
    pub fn value(&self, counter: Option<Counter>) -> Option<f64> {
        let counter = counter?;
        let mut value = PDH_FMT_COUNTERVALUE::default();
        // SAFETY: the counter belongs to this open query and the format
        // guarantees that the double member is the one written.
        unsafe {
            let format = PDH_FMT_DOUBLE | NO_CAP;
            let status =
                PdhGetFormattedCounterValue(counter.0, format, ptr::null_mut(), &mut value);
            (status == 0 && value.CStatus <= 1).then_some(value.Anonymous.doubleValue)
        }
    }

    /// Every instance of a wildcard counter with its value.
    pub fn values(&self, counter: Option<Counter>) -> Option<Vec<(String, f64)>> {
        let counter = counter?;
        let format = PDH_FMT_DOUBLE | NO_CAP;
        let (mut size, mut count) = (0, 0);
        // SAFETY: a null buffer asks for the size in bytes.
        let status = unsafe {
            PdhGetFormattedCounterArrayW(counter.0, format, &mut size, &mut count, ptr::null_mut())
        };
        if status != PDH_MORE_DATA {
            return None;
        }
        // Whole items, so that the buffer is aligned. Names go after them.
        let item = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let mut buffer =
            vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(item)];
        // SAFETY: the buffer holds at least `size` bytes. On success it starts
        // with `count` items whose names point inside the same buffer.
        unsafe {
            let items = buffer.as_mut_ptr();
            if PdhGetFormattedCounterArrayW(counter.0, format, &mut size, &mut count, items) != 0 {
                return None;
            }
            Some(
                slice::from_raw_parts(items, count as usize)
                    .iter()
                    .filter(|i| i.FmtValue.CStatus <= 1)
                    .map(|i| {
                        let length = (0..).take_while(|&n| *i.szName.add(n) != 0).count();
                        let name = slice::from_raw_parts(i.szName, length);
                        (
                            String::from_utf16_lossy(name),
                            i.FmtValue.Anonymous.doubleValue,
                        )
                    })
                    .collect(),
            )
        }
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: closes the handle opened in `open` exactly once.
        unsafe { PdhCloseQuery(self.0) };
    }
}
