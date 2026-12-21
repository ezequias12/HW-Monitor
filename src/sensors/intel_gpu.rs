//! Integrated GPU (Intel and Qualcomm Adreno): load and shared memory from
//! the Windows graphics kernel. Intel temperature and clock come from the
//! elevated helper.
use super::{Provider, Sample, pdh};
use crate::metrics::{
    Metric::{IgpuClock, IgpuLoad, IgpuMemory, IgpuPower, IgpuTemp},
    Reading, Section,
};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows_sys::{
    Wdk::Graphics::Direct3D::{
        D3DKMT_QUERYSTATISTICS, D3DKMT_QUERYSTATISTICS_ADAPTER, D3DKMT_QUERYSTATISTICS_NODE,
        D3DKMTQueryStatistics,
    },
    Win32::Foundation::LUID,
};

const INTEL: u32 = 0x8086;
/// "QCOM" in little-endian ASCII, as DXGI reports for Qualcomm Adreno GPUs.
const QUALCOMM: u32 = 0x4D4F_4351;
/// Integrated GPUs reserve a token amount of dedicated memory. Discrete cards
/// such as Intel Arc have gigabytes of it.
const DEDICATED_LIMIT: usize = 1 << 30;
const RETRY: Duration = Duration::from_secs(30);
#[cfg(target_arch = "aarch64")]
pub const ABSENT: &str = "GPU integrada no detectada";
#[cfg(not(target_arch = "aarch64"))]
pub const ABSENT: &str = "GPU integrada no detectada. Revisá que esté activada en la BIOS";

struct Adapter {
    name: String,
    vendor: u32,
    luid: LUID,
    shared: f64,
}

fn is_supported_igpu(vendor: u32, dedicated: usize) -> bool {
    (vendor == INTEL || vendor == QUALCOMM) && dedicated < DEDICATED_LIMIT
}

fn find() -> Option<Adapter> {
    // SAFETY: plain COM calls. The wrappers release every interface.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        (0..)
            .map_while(|i| factory.EnumAdapters1(i).ok())
            .filter_map(|a| a.GetDesc1().ok())
            .find(|d| is_supported_igpu(d.VendorId, d.DedicatedVideoMemory))
            .map(|d| Adapter {
                name: {
                    let end = d.Description.iter().position(|c| *c == 0).unwrap_or(128);
                    String::from_utf16_lossy(&d.Description[..end])
                        .replace("(R)", "")
                        .replace("(TM)", "")
                },
                vendor: d.VendorId,
                luid: LUID {
                    LowPart: d.AdapterLuid.LowPart,
                    HighPart: d.AdapterLuid.HighPart,
                },
                shared: d.SharedSystemMemory as f64,
            })
    }
}

fn query(luid: LUID, kind: i32, node: u32) -> Option<D3DKMT_QUERYSTATISTICS> {
    let mut q = D3DKMT_QUERYSTATISTICS {
        Type: kind,
        AdapterLuid: luid,
        ..Default::default()
    };
    q.Anonymous.QueryNode.NodeId = node;
    // SAFETY: the kernel fills QueryResult inside this exclusive borrow.
    (unsafe { D3DKMTQueryStatistics(&raw mut q) } == 0).then_some(q)
}

struct Active {
    adapter: Adapter,
    query: pdh::Query,
    memory: Option<pdh::Counter>,
    power: Option<pdh::Counter>,
    /// Accumulated busy time per engine, in 100 ns units.
    nodes: Vec<i64>,
    at: Instant,
}

impl Active {
    fn open() -> Option<Self> {
        let adapter = find()?;
        let query_pdh = pdh::Query::open()?;
        let LUID { LowPart, HighPart } = adapter.luid;
        let active = Self {
            memory: query_pdh.add(&format!(
                r"\GPU Adapter Memory(luid_0x{HighPart:08X}_0x{LowPart:08X}_phys_0)\Shared Usage"
            )),
            // PP1 is the graphics power plane on Intel packages; Qualcomm does not expose RAPL.
            power: (adapter.vendor == INTEL)
                .then(|| query_pdh.add(r"\Energy Meter(RAPL_Package0_PP1)\Power"))
                .flatten(),
            query: query_pdh,
            nodes: busy(adapter.luid)?,
            at: Instant::now(),
            adapter,
        };
        active.query.collect();
        Some(active)
    }

    /// Busiest engine, like Task Manager. `None` when the adapter is gone.
    fn load(&mut self) -> Option<f64> {
        let nodes = busy(self.adapter.luid)?;
        let elapsed = self.at.elapsed().as_nanos() as f64 / 100.;
        let load = nodes
            .iter()
            .zip(&self.nodes)
            .map(|(now, before)| (now - before) as f64 / elapsed.max(1.) * 100.)
            .fold(0., f64::max);
        self.nodes = nodes;
        self.at = Instant::now();
        Some(load.clamp(0., 100.))
    }
}

fn busy(luid: LUID) -> Option<Vec<i64>> {
    let info = query(luid, D3DKMT_QUERYSTATISTICS_ADAPTER, 0)?;
    // SAFETY: the query type selects the active union member.
    let count = unsafe { info.QueryResult.AdapterInformation.NodeCount }.min(64);
    (0..count)
        .map(|node| {
            let q = query(luid, D3DKMT_QUERYSTATISTICS_NODE, node)?;
            // SAFETY: as above.
            Some(unsafe { q.QueryResult.NodeInformation.GlobalInformation.RunningTime })
        })
        .collect()
}

pub struct IntelGpu {
    active: Option<Active>,
    retry: Instant,
}

impl IntelGpu {
    pub fn new() -> Self {
        Self {
            active: Active::open(),
            retry: Instant::now() + RETRY,
        }
    }
}

impl Provider for IntelGpu {
    fn name(&self) -> Option<(Section, String)> {
        Some((Section::Igpu, self.active.as_ref()?.adapter.name.clone()))
    }

    fn sample(&mut self, out: &mut Sample) {
        let own = [IgpuLoad, IgpuMemory, IgpuPower];
        if !out.wants_any(&own) && !out.wants_any(&[IgpuTemp, IgpuClock]) {
            return;
        }
        if self.active.is_none() && Instant::now() >= self.retry {
            *self = Self::new();
        }
        let load = self.active.as_mut().and_then(Active::load);
        if load.is_none() {
            // A driver update gives the adapter a new LUID.
            self.active = None;
        }
        let Some(a) = &self.active else {
            for m in own.into_iter().chain([IgpuTemp, IgpuClock]) {
                out.put(m, None, ABSENT);
            }
            return;
        };
        let reason = "Windows no informa este dato";
        a.query.collect();
        out.put(IgpuLoad, load, reason);
        out.set(
            IgpuMemory,
            a.query.value(a.memory).map_or_else(
                || Reading::missing(reason),
                |used| Reading::Used {
                    used,
                    total: a.adapter.shared,
                },
            ),
        );
        out.put(
            IgpuPower,
            a.query.value(a.power).map(|mw| mw / 1000.),
            reason,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn statistics_layout_matches_the_kernel() {
        // Offsets observed working on Windows 11 x64.
        assert_eq!(offset_of!(D3DKMT_QUERYSTATISTICS, AdapterLuid), 4);
        assert_eq!(offset_of!(D3DKMT_QUERYSTATISTICS, QueryResult), 24);
        assert_eq!(offset_of!(D3DKMT_QUERYSTATISTICS, Anonymous), 800);
    }

    #[test]
    fn accepts_intel_and_qualcomm_integrated_gpus_only() {
        assert!(is_supported_igpu(INTEL, 128 << 20));
        assert!(is_supported_igpu(QUALCOMM, 128 << 20));
        assert!(!is_supported_igpu(INTEL, 4 << 30));
        assert!(!is_supported_igpu(QUALCOMM, DEDICATED_LIMIT));
        assert!(!is_supported_igpu(0x10DE, 0));
        assert!(!is_supported_igpu(0x1002, 128 << 20));
        assert!(!is_supported_igpu(0x1414, 0));
    }
}
