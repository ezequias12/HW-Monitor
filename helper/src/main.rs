#![windows_subsystem = "windows"]
//! Elevated half of HW Monitor. Reads three values through the signed PawnIO
//! driver and publishes them on a write-only named pipe. It takes no input.

mod pawnio;
mod pipe;

use hw_sensors::Sample;
use pawnio::Module;
use std::{env, io, process::ExitCode, thread, time::Duration};

const PACKAGE_THERM_STATUS: u64 = 0x1b1;
const TEMPERATURE_TARGET: u64 = 0x1a2;
/// Offsets from MCHBAR. Comet Lake has no public description of them, so the
/// layout was checked on an i3-10100: the clock field reads 66 (1100 MHz, the
/// maximum of its UHD 630) under full GPU load and 0 in RC6, and the
/// temperature follows the GPU load independently from the cores.
const GT_PERF_STATUS: u64 = 0x5948;
const GT_TEMPERATURE: u64 = 0x5980;

const READS: u32 = 5;
const READ_GAP: Duration = Duration::from_millis(100);

struct Sensors {
    msr: io::Result<Module>,
    mchbar: io::Result<Module>,
}

/// Family 6, model 0xA5: the only processor where the offsets were verified.
#[cfg(target_arch = "x86_64")]
fn comet_lake() -> bool {
    let id = std::arch::x86_64::__cpuid(1).eax;
    let family = id >> 8 & 0xf;
    let model = id >> 4 & 0xf | id >> 12 & 0xf0;
    family == 6 && model == 0xa5
}

/// It compiles for ARM, but there is nothing that it can read there.
#[cfg(not(target_arch = "x86_64"))]
fn comet_lake() -> bool {
    false
}

impl Sensors {
    fn open() -> Self {
        Self {
            msr: Module::load(include_bytes!("../modules/IntelMSR.bin")),
            mchbar: if comet_lake() {
                Module::load(include_bytes!("../modules/IntelMCHBAR.bin"))
            } else {
                Err(io::ErrorKind::Unsupported.into())
            },
        }
    }

    fn msr(&self, register: u64) -> Option<u64> {
        self.msr
            .as_ref()
            .ok()?
            .read("ioctl_read_msr", register)
            .ok()
    }

    fn mchbar(&self, offset: u64) -> Option<u64> {
        self.mchbar
            .as_ref()
            .ok()?
            .read("ioctl_read_dword", offset)
            .ok()
    }

    /// Takes about half a second. The GPU sleeps between frames, so a single
    /// read of its clock would be zero most of the time.
    fn sample(&self) -> Sample {
        let mut clocks = Vec::with_capacity(READS as usize);
        for _ in 0..READS {
            thread::sleep(READ_GAP);
            clocks.extend(self.mchbar(GT_PERF_STATUS).map(gt_clock));
        }
        Sample {
            cpu_temp: self
                .msr(TEMPERATURE_TARGET)
                .zip(self.msr(PACKAGE_THERM_STATUS))
                .and_then(|(target, status)| package_temp(target, status)),
            igpu_temp: self
                .mchbar(GT_TEMPERATURE)
                .map(|v| (v & 0xff) as f32)
                .filter(|t| (1. ..=110.).contains(t)),
            igpu_mhz: awake_average(&clocks),
        }
    }
}

/// The package sensor reports degrees below the throttling point (TjMax).
fn package_temp(target: u64, status: u64) -> Option<f32> {
    let tj_max = (target >> 16 & 0xff) as f32;
    let below = (status >> 16 & 0x7f) as f32;
    (tj_max > 0. && below < tj_max).then_some(tj_max - below)
}

/// Bits 25:17 hold the clock in units of 16.67 MHz.
fn gt_clock(status: u64) -> f32 {
    (status >> 17 & 0x1ff) as f32 * 50. / 3.
}

fn awake_average(clocks: &[f32]) -> Option<f32> {
    if clocks.is_empty() {
        return None;
    }
    let awake: Vec<_> = clocks.iter().filter(|c| **c > 0.).collect();
    Some(awake.iter().copied().sum::<f32>() / awake.len().max(1) as f32)
}

/// Diagnostics for the installer: prints what each source returns.
fn probe() {
    let s = Sensors::open();
    println!("msr: {:?}", s.msr.as_ref().map(|_| "ok"));
    println!("mchbar: {:?}", s.mchbar.as_ref().map(|_| "ok"));
    for _ in 0..4 {
        println!("{:?}", s.sample());
    }
}

fn main() -> ExitCode {
    if env::args().nth(1).as_deref() == Some("--probe") {
        probe();
        return ExitCode::SUCCESS;
    }
    let sensors = Sensors::open();
    match pipe::serve(|| sensors.sample()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_temperature_counts_down_from_tj_max() {
        assert_eq!(package_temp(0x641400, 0x882a0000), Some(58.));
        assert_eq!(package_temp(0, 0), None);
    }

    #[test]
    fn graphics_clock_matches_the_recorded_registers() {
        assert_eq!(gt_clock(0x8442a3).round(), 1100.);
        assert_eq!(gt_clock(0x361b6a).round(), 450.);
        assert_eq!(gt_clock(0), 0.);
    }

    #[test]
    fn sleeping_reads_do_not_drag_the_clock_down() {
        assert_eq!(awake_average(&[0., 1100., 0., 900.]), Some(1000.));
        assert_eq!(awake_average(&[0., 0.]), Some(0.));
        assert_eq!(awake_average(&[]), None);
    }
}
