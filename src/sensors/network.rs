use super::{Provider, Sample};
use crate::metrics::Metric::{NetDown, NetUp};
use std::{ptr, slice, time::Instant};
use windows_sys::Win32::NetworkManagement::{
    IpHelper::{FreeMibTable, GetIfEntry2, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2},
    Ndis::NET_LUID_LH,
};

/// Samples between two looks at the whole list of adapters. Windows takes
/// several milliseconds to build it, most of them for virtual ones.
const LIST_EVERY: u32 = 15;

#[derive(Default)]
pub struct Network {
    last: Option<(Instant, u64, u64)>,
    /// Physical adapters. Virtual ones would count the same traffic twice.
    adapters: Vec<NET_LUID_LH>,
    age: u32,
}

impl Network {
    /// Bytes received and sent by the physical adapters.
    fn totals(&mut self) -> Option<(u64, u64)> {
        self.age += 1;
        if self.adapters.is_empty() || self.age >= LIST_EVERY {
            self.age = 0;
            self.adapters = adapters()?;
        }
        let mut sum = (0, 0);
        for adapter in &self.adapters {
            let mut row = MIB_IF_ROW2 {
                InterfaceLuid: *adapter,
                ..Default::default()
            };
            // SAFETY: the row is filled in place. An unplugged adapter fails and
            // is left out.
            if unsafe { GetIfEntry2(&mut row) } == 0 {
                sum.0 += row.InOctets;
                sum.1 += row.OutOctets;
            }
        }
        Some(sum)
    }
}

fn adapters() -> Option<Vec<NET_LUID_LH>> {
    const HARDWARE: u8 = 1;
    const FILTER: u8 = 2;
    let mut table: *mut MIB_IF_TABLE2 = ptr::null_mut();
    // SAFETY: on success the table holds NumEntries rows until it is freed.
    unsafe {
        if GetIfTable2(&mut table) != 0 {
            return None;
        }
        let rows = slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let list = rows
            .iter()
            .filter(|r| {
                let flags = r.InterfaceAndOperStatusFlags._bitfield;
                flags & HARDWARE != 0 && flags & FILTER == 0
            })
            .map(|r| r.InterfaceLuid)
            .collect();
        FreeMibTable(table.cast());
        Some(list)
    }
}

impl Provider for Network {
    fn sample(&mut self, out: &mut Sample) {
        if !out.wants_any(&[NetDown, NetUp]) {
            *self = Self::default();
            return;
        }
        let now = Instant::now();
        let current = self.totals();
        let rate = self.last.zip(current).map(|((then, down, up), (d, u))| {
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
        self.last = current.map(|(d, u)| (now, d, u));
    }
}
