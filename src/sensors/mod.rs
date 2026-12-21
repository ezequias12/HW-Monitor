//! Sensor layer. The rest of the app only sees `Sensors::sample`, so a data
//! source can be replaced without touching state, settings or UI.
mod cpu;
mod helper;
mod intel_gpu;
mod memory;
mod network;
mod nvidia;
mod pdh;
mod processes;
mod storage;
mod system;
mod thermal;

use crate::metrics::{Metric, Reading, Section, Table};

pub use intel_gpu::ABSENT as INTEL_ABSENT;
pub use nvidia::ABSENT as NVIDIA_ABSENT;

/// One pass over the enabled metrics.
pub struct Sample {
    wanted: Table<bool>,
    pub readings: Table<Reading>,
}

impl Sample {
    pub fn new(wanted: Table<bool>) -> Self {
        Self {
            wanted,
            readings: Table::filled(Reading::missing("Sin lectura todavía")),
        }
    }

    pub fn wants(&self, m: Metric) -> bool {
        self.wanted[m]
    }

    pub fn wants_any(&self, list: &[Metric]) -> bool {
        list.iter().any(|m| self.wanted[*m])
    }

    pub fn set(&mut self, m: Metric, reading: Reading) {
        self.readings[m] = reading;
    }

    /// Stores a value, or the reason when the source did not provide one.
    pub fn put(&mut self, m: Metric, value: Option<f64>, reason: &str) {
        self.readings[m] = match value {
            Some(v) if v.is_finite() => Reading::Value(v),
            _ => Reading::missing(reason),
        };
    }
}

/// A source must never panic or block for long. Whatever it cannot read it
/// reports as `Reading::Missing`.
pub trait Provider {
    fn sample(&mut self, out: &mut Sample);

    /// Hardware behind a section, once known.
    fn name(&self) -> Option<(Section, String)> {
        None
    }
}

pub struct Sensors(Vec<Box<dyn Provider>>);

impl Sensors {
    pub fn new() -> Self {
        // The helper runs last: it completes the integrated GPU readings.
        Self(vec![
            Box::new(cpu::Cpu::new()),
            Box::new(nvidia::Nvidia::new()),
            Box::new(intel_gpu::IntelGpu::new()),
            Box::new(memory::Memory),
            Box::new(storage::Storage::new()),
            Box::new(network::Network::default()),
            Box::new(processes::Processes::default()),
            Box::new(system::System),
            Box::new(helper::Helper::new()),
        ])
    }

    pub fn sample(&mut self, wanted: Table<bool>) -> Table<Reading> {
        let mut out = Sample::new(wanted);
        for provider in &mut self.0 {
            provider.sample(&mut out);
        }
        out.readings
    }

    pub fn names(&self) -> Vec<(Section, String)> {
        self.0.iter().filter_map(|p| p.name()).collect()
    }
}
