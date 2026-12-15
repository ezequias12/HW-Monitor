use super::{Provider, Sample};
use crate::metrics::Metric::{NetDown, NetUp};
use std::{ptr, slice, time::Instant};
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};

#[derive(Default)]
pub struct Network(Option<(Instant, u64, u64)>);

/// Bytes received and sent by physical adapters. Virtual ones would count the
/// same traffic twice.
fn totals() -> Option<(u64, u64)> {
    const HARDWARE: u8 = 1;
    const FILTER: u8 = 2;
    let mut table: *mut MIB_IF_TABLE2 = ptr::null_mut();
    // SAFETY: on success the table holds NumEntries rows until it is freed.
    unsafe {
        if GetIfTable2(&mut table) != 0 {
            return None;
        }
        let rows = slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let sum = rows
            .iter()
            .filter(|r| {
                let flags = r.InterfaceAndOperStatusFlags._bitfield;
                flags & HARDWARE != 0 && flags & FILTER == 0
            })
            .fold((0, 0), |(i, o), r| (i + r.InOctets, o + r.OutOctets));
        FreeMibTable(table.cast());
        Some(sum)
    }
}

impl Provider for Network {
    fn sample(&mut self, out: &mut Sample) {
        if !out.wants_any(&[NetDown, NetUp]) {
            self.0 = None;
            return;
        }
        let now = Instant::now();
        let current = totals();
        let rate = self.0.zip(current).map(|((then, down, up), (d, u))| {
            let seconds = now.duration_since(then).as_secs_f64().max(0.001);
            // Counters restart when an adapter is reset.
            (
                d.saturating_sub(down) as f64 / seconds,
                u.saturating_sub(up) as f64 / seconds,
            )
        });
        let reason = "Esperando la segunda lectura";
        out.put(NetDown, rate.map(|r| r.0), reason);
        out.put(NetUp, rate.map(|r| r.1), reason);
        self.0 = current.map(|(d, u)| (now, d, u));
    }
}
