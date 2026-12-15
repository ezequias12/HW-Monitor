use super::{Provider, Sample};
use crate::metrics::{
    Metric::{Commit, Ram},
    Reading,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

pub struct Memory;

impl Provider for Memory {
    fn sample(&mut self, out: &mut Sample) {
        if !out.wants_any(&[Ram, Commit]) {
            return;
        }
        let mut status = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: dwLength is initialized as the API requires.
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
        // What Windows calls "page file" here is the commit limit: RAM plus page files.
        for (metric, total, free) in [
            (Ram, status.ullTotalPhys, status.ullAvailPhys),
            (Commit, status.ullTotalPageFile, status.ullAvailPageFile),
        ] {
            out.set(
                metric,
                if ok {
                    Reading::Used {
                        used: total.saturating_sub(free) as f64,
                        total: total as f64,
                    }
                } else {
                    Reading::missing("Windows no informó la memoria")
                },
            );
        }
    }
}
