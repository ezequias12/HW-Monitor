//! Top processes by CPU, GPU and memory. Instances of one program are added up.
use super::{Provider, Sample, pdh};
use crate::metrics::{
    Metric::{TopCpu, TopGpu, TopRam},
    Reading,
};
use std::{
    collections::HashMap,
    ffi::c_void,
    slice,
    time::{Duration, Instant},
};
use windows_sys::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SystemProcessInformation,
};

/// Walking every process is the most expensive read, and a ranking that
/// changes faster than this is hard to follow.
const PERIOD: Duration = Duration::from_secs(2);
const TOP: usize = 3;
const MISMATCH: i32 = 0xC000_0004_u32 as i32;

/// Leading part of SYSTEM_PROCESS_INFORMATION on x64.
#[repr(C)]
struct Entry {
    next: u32,
    threads: u32,
    private_working_set: i64,
    _faults: [u32; 2],
    _cycles: u64,
    created: i64,
    user: i64,
    kernel: i64,
    name_bytes: u16,
    _name_capacity: u16,
    name: *const u16,
    _priority: i32,
    pid: usize,
}

struct Process {
    id: (usize, i64),
    name: String,
    cpu: i64,
    memory: i64,
}

#[derive(Default)]
pub struct Processes {
    buffer: Vec<u64>,
    cpu: HashMap<(usize, i64), i64>,
    at: Option<Instant>,
    gpu: Option<Gpu>,
    last: Option<[Reading; 3]>,
}

struct Gpu {
    query: pdh::Query,
    engines: Option<pdh::Counter>,
}

impl Gpu {
    fn open() -> Option<Self> {
        let query = pdh::Query::open()?;
        let engines = query.add(r"\GPU Engine(*)\Utilization Percentage");
        Some(Self { query, engines })
    }
}

impl Processes {
    fn list(&mut self) -> Option<Vec<Process>> {
        self.buffer.resize(self.buffer.len().max(64 * 1024), 0);
        loop {
            let size = self.buffer.len() * 8;
            let mut needed = 0;
            // SAFETY: the buffer is 8-byte aligned and its size is exact.
            let status = unsafe {
                NtQuerySystemInformation(
                    SystemProcessInformation,
                    self.buffer.as_mut_ptr().cast(),
                    size as u32,
                    &mut needed,
                )
            };
            match status {
                0 => break,
                MISMATCH if needed as usize > size => {
                    self.buffer.resize(needed as usize / 8 + 8 * 1024, 0)
                }
                _ => return None,
            }
        }
        let mut list = Vec::new();
        let mut at: *const c_void = self.buffer.as_ptr().cast();
        loop {
            // SAFETY: the kernel chains aligned entries inside the buffer and
            // name pointers refer to the same buffer, which is not modified.
            unsafe {
                let e = &*at.cast::<Entry>();
                if e.pid != 0 && !e.name.is_null() {
                    let name = slice::from_raw_parts(e.name, e.name_bytes as usize / 2);
                    let name = String::from_utf16_lossy(name);
                    list.push(Process {
                        id: (e.pid, e.created),
                        name: name.strip_suffix(".exe").map(Into::into).unwrap_or(name),
                        cpu: e.user + e.kernel,
                        memory: e.private_working_set,
                    });
                }
                if e.next == 0 {
                    return Some(list);
                }
                at = at.byte_add(e.next as usize);
            }
        }
    }

    fn refresh(&mut self, gpu: bool) -> Option<[Reading; 3]> {
        let list = self.list()?;
        let now = Instant::now();
        let elapsed = self
            .at
            .replace(now)
            .map(|t| now.duration_since(t).as_nanos() as f64 / 100.);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let before = std::mem::take(&mut self.cpu);
        let mut groups = HashMap::<&str, (i64, i64)>::new();
        for p in &list {
            let spent = before.get(&p.id).map_or(0, |b| p.cpu - b);
            let group = groups.entry(&p.name).or_default();
            group.0 += spent;
            group.1 += p.memory;
            self.cpu.insert(p.id, p.cpu);
        }
        let cpu = match elapsed {
            None => Reading::missing("Esperando la segunda lectura"),
            Some(t) => Reading::Text(top(
                groups
                    .iter()
                    .map(|(name, g)| (*name, g.0 as f64 / t / cores * 100.)),
                percent,
            )),
        };
        let ram = Reading::Text(top(
            groups
                .iter()
                .map(|(name, g)| (*name, g.1 as f64 / (1024. * 1024.))),
            |v| {
                if v >= 1024. {
                    format!("{:.1} GB", v / 1024.)
                } else {
                    format!("{v:.0} MB")
                }
            },
        ));
        // The counter query only stays open while somebody looks at it.
        self.gpu = if gpu {
            self.gpu.take().or_else(Gpu::open)
        } else {
            None
        };
        let gpu = match &self.gpu {
            None => Reading::missing("Windows no expone este contador"),
            Some(Gpu { query, engines }) => {
                query.collect();
                match query.values(*engines) {
                    None => Reading::missing("Esperando la segunda lectura"),
                    Some(engines) => {
                        let names = list.iter().map(|p| (p.id.0, p.name.as_str())).collect();
                        let busy = busiest(&engines, &names);
                        if busy.is_empty() {
                            Reading::Text("Sin actividad".into())
                        } else {
                            Reading::Text(top(busy.into_iter(), percent))
                        }
                    }
                }
            }
        };
        Some([cpu, gpu, ram])
    }
}

fn percent(v: f64) -> String {
    format!("{v:.1} %")
}

/// Load of every program on its busiest engine, which is what Task Manager
/// shows. Instances are named `pid_<pid>_luid_<adapter>_..._eng_<n>_engtype_<x>`.
fn busiest<'a>(
    engines: &[(String, f64)],
    names: &HashMap<usize, &'a str>,
) -> HashMap<&'a str, f64> {
    let mut per_engine = HashMap::<(&str, &str), f64>::new();
    for (instance, value) in engines {
        let Some((pid, engine)) = instance
            .strip_prefix("pid_")
            .and_then(|rest| rest.split_once('_'))
        else {
            continue;
        };
        if let Some(name) = pid.parse().ok().and_then(|pid: usize| names.get(&pid)) {
            *per_engine.entry((name, engine)).or_default() += value;
        }
    }
    let mut busiest = HashMap::new();
    for ((name, _), value) in per_engine {
        // Anything lower is displayed as zero.
        if value >= 0.05 {
            let most = busiest.entry(name).or_insert(0f64);
            *most = most.max(value.min(100.));
        }
    }
    busiest
}

/// One `name<TAB>value` line per process.
fn top<'a>(
    programs: impl Iterator<Item = (&'a str, f64)>,
    format: impl Fn(f64) -> String,
) -> String {
    let mut rows: Vec<_> = programs.collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    rows.iter()
        .take(TOP)
        .map(|(name, v)| format!("{name}\t{}", format(*v)))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Provider for Processes {
    fn sample(&mut self, out: &mut Sample) {
        if !out.wants_any(&[TopCpu, TopGpu, TopRam]) {
            *self = Self::default();
            return;
        }
        if self.at.is_none_or(|t| t.elapsed() >= PERIOD) {
            self.last = self.refresh(out.wants(TopGpu));
        }
        let readings = self
            .last
            .clone()
            .unwrap_or_else(|| [(); 3].map(|_| Reading::missing("Windows no listó los procesos")));
        for (metric, reading) in [TopCpu, TopGpu, TopRam].into_iter().zip(readings) {
            out.set(metric, reading);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_this_process_and_ranks_by_value() {
        let mut p = Processes::default();
        let pid = std::process::id() as usize;
        let list = p.list().unwrap();
        assert!(list.iter().any(|e| e.id.0 == pid && e.memory > 0));
        let programs = [("a", 1.), ("b", 9.), ("c", 5.), ("d", 0.)];
        let text = top(programs.into_iter(), |v| format!("{v}"));
        assert_eq!(text, "b\t9\nc\t5\na\t1");
    }

    #[test]
    fn gpu_load_is_the_busiest_engine_of_each_program() {
        let names = HashMap::from([(10, "game"), (11, "game"), (12, "video"), (13, "idle")]);
        let engines = [
            ("pid_10_luid_0x0_0xA_phys_0_eng_0_engtype_3D", 30.),
            ("pid_11_luid_0x0_0xA_phys_0_eng_0_engtype_3D", 25.),
            ("pid_10_luid_0x0_0xA_phys_0_eng_1_engtype_Copy", 40.),
            ("pid_12_luid_0x0_0xB_phys_0_eng_3_engtype_VideoDecode", 7.),
            ("pid_13_luid_0x0_0xB_phys_0_eng_0_engtype_3D", 0.),
            ("pid_99_luid_0x0_0xB_phys_0_eng_0_engtype_3D", 90.),
            ("garbage", 50.),
        ]
        .map(|(name, v)| (name.to_owned(), v));
        let busy = busiest(&engines, &names);
        assert_eq!(busy, HashMap::from([("game", 55.), ("video", 7.)]));
    }
}
