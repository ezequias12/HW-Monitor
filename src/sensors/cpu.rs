use super::{Provider, Sample, pdh};
use crate::metrics::{
    Metric::{CpuClock, CpuLoad, CpuPower},
    Section,
};
use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

const REASON: &str = "Windows no expone este contador";

struct Counters {
    query: pdh::Query,
    utility: Option<pdh::Counter>,
    performance: Option<pdh::Counter>,
    base_clock: Option<pdh::Counter>,
    power: Option<pdh::Counter>,
}

pub struct Cpu(Option<Counters>, Option<String>);

fn model() -> Option<String> {
    let name: String = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .ok()?
        .get_value("ProcessorNameString")
        .ok()?;
    let name = name.replace("(R)", "").replace("(TM)", "");
    Some(name.split(" CPU").next()?.trim().to_owned())
}

impl Cpu {
    pub fn new() -> Self {
        let counters = pdh::Query::open().map(|query| {
            let counters = Counters {
                // "Utility" is what Task Manager displays.
                utility: query.add(r"\Processor Information(_Total)\% Processor Utility"),
                performance: query.add(r"\Processor Information(_Total)\% Processor Performance"),
                base_clock: query.add(r"\Processor Information(_Total)\Processor Frequency"),
                power: query.add(r"\Energy Meter(RAPL_Package0_PKG)\Power"),
                query,
            };
            counters.query.collect();
            counters
        });
        Self(counters, model())
    }
}

impl Provider for Cpu {
    fn name(&self) -> Option<(Section, String)> {
        Some((Section::Cpu, self.1.clone()?))
    }

    fn sample(&mut self, out: &mut Sample) {
        if !out.wants_any(&[CpuLoad, CpuClock, CpuPower]) {
            return;
        }
        let Some(c) = &self.0 else {
            for m in [CpuLoad, CpuClock, CpuPower] {
                out.put(m, None, REASON);
            }
            return;
        };
        c.query.collect();
        // Turbo can push utility above 100 %.
        let load = c.query.value(c.utility).map(|v| v.clamp(0., 100.));
        out.put(CpuLoad, load, REASON);
        let clock = c
            .query
            .value(c.base_clock)
            .zip(c.query.value(c.performance))
            .map(|(base, percent)| base * percent / 100.);
        out.put(CpuClock, clock, REASON);
        // Energy Meter reports milliwatts.
        let power = c.query.value(c.power).map(|mw| mw / 1000.);
        out.put(CpuPower, power, REASON);
    }
}
