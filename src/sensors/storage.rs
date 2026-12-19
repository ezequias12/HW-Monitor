use super::{Provider, Sample, pdh};
use crate::metrics::{
    Metric::{DiskFree, DiskRead, DiskUsed, DiskWrite},
    Reading,
};
use std::ptr;
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives,
};

const FIXED: u32 = 3;
const GIB: f64 = 1024. * 1024. * 1024.;

struct Counters {
    query: pdh::Query,
    read: Option<pdh::Counter>,
    write: Option<pdh::Counter>,
}

/// Counters are opened on first use: this section is optional.
pub struct Storage(Option<Counters>);

impl Storage {
    pub fn new() -> Self {
        Self(None)
    }
}

/// Free and total bytes of a fixed drive, from its root such as `C:\\`.
fn space(root: &str) -> Option<(u64, u64)> {
    let root: Vec<u16> = root.encode_utf16().chain([0]).collect();
    let (mut free, mut total) = (0, 0);
    // SAFETY: the root path is NUL terminated and the outputs are valid.
    let ok = unsafe {
        GetDriveTypeW(root.as_ptr()) == FIXED
            && GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, ptr::null_mut()) != 0
    };
    ok.then_some((free, total))
}

fn free_space() -> Vec<String> {
    // SAFETY: no arguments. Zero means failure and yields no drives.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & 1 << i != 0)
        .filter_map(|i| {
            let letter = (b'A' + i) as char;
            space(&format!("{letter}:\\")).map(|(free, total)| {
                format!(
                    "{letter}: {:.0} / {:.0} GB",
                    free as f64 / GIB,
                    total as f64 / GIB
                )
            })
        })
        .collect()
}

/// The drive Windows runs from, which is what skins mean by "the disk".
fn system_drive() -> Reading {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    match space(&format!("{drive}\\")) {
        Some((free, total)) => Reading::Used {
            used: total.saturating_sub(free) as f64,
            total: total as f64,
        },
        None => Reading::missing(format!("Windows no informó el espacio de {drive}")),
    }
}

impl Provider for Storage {
    fn sample(&mut self, out: &mut Sample) {
        if out.wants(DiskFree) {
            let drives = free_space();
            out.set(
                DiskFree,
                if drives.is_empty() {
                    Reading::missing("No se encontraron unidades fijas")
                } else {
                    Reading::Text(drives.join("\n"))
                },
            );
        }
        if out.wants(DiskUsed) {
            out.set(DiskUsed, system_drive());
        }
        if !out.wants_any(&[DiskRead, DiskWrite]) {
            self.0 = None;
            return;
        }
        if self.0.is_none() {
            self.0 = pdh::Query::open().map(|query| Counters {
                read: query.add(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec"),
                write: query.add(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec"),
                query,
            });
        }
        let Some(c) = &self.0 else { return };
        c.query.collect();
        let reason = "Esperando la segunda lectura";
        out.put(DiskRead, c.query.value(c.read), reason);
        out.put(DiskWrite, c.query.value(c.write), reason);
    }
}
