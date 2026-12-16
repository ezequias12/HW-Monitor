//! Client of the elevated helper. A thread blocks on the pipe and keeps the
//! latest sample, so a slow or missing helper never delays the other sensors.
use super::{Provider, Sample, intel_gpu::ABSENT};
use crate::metrics::{
    Metric::{CpuTemp, IgpuClock, IgpuLoad, IgpuTemp},
    Reading,
};
use hw_sensors::{PIPE, SIZE, TASK};
use std::{
    fs::File,
    io::Read,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Storage::FileSystem::SECURITY_IDENTIFICATION, System::Threading::CREATE_NO_WINDOW,
};

const STALE: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_secs(30);
const NOT_INSTALLED: &str = "Falta ejecutar instalar-sensores.bat";
const STARTING: &str = "Iniciando el lector de sensores";
const NO_DRIVER: &str = "PawnIO no responde. Ejecutá instalar-sensores.bat";
const NO_ARM: &str = "No disponible en procesadores ARM";
const NO_FIELD: &str = "Lector viejo o CPU sin soporte. Ver README";

#[derive(Default)]
struct Shared {
    wanted: AtomicBool,
    /// Last sample, or why there is none.
    last: Mutex<Option<Result<(Instant, hw_sensors::Sample), &'static str>>>,
}

impl Shared {
    fn store(&self, value: Result<(Instant, hw_sensors::Sample), &'static str>) {
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(value);
    }
}

pub struct Helper(Arc<Shared>);

fn connect() -> Option<File> {
    File::options()
        .read(true)
        // The server may identify this process but not act on its behalf.
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(PIPE)
        .ok()
}

/// Runs the scheduled task. It was registered once with administrator rights,
/// so no prompt is shown.
fn launch() -> bool {
    Command::new(r"C:\Windows\System32\schtasks.exe")
        .args(["/run", "/tn", TASK])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn listen(shared: &Weak<Shared>) {
    let mut launched: Option<Instant> = None;
    loop {
        let Some(s) = shared.upgrade() else { return };
        if !s.wanted.load(Ordering::Relaxed) {
            drop(s);
            thread::sleep(Duration::from_secs(1));
            continue;
        }
        if let Some(mut pipe) = connect() {
            drop(s);
            let mut data = [0; SIZE];
            while pipe.read_exact(&mut data).is_ok() {
                let Some(s) = shared.upgrade() else { return };
                // Disconnecting lets the helper exit when nobody needs it.
                if !s.wanted.load(Ordering::Relaxed) {
                    break;
                }
                if let Some(sample) = hw_sensors::Sample::decode(&data) {
                    s.store(Ok((Instant::now(), sample)));
                }
            }
        } else if launched.is_none_or(|t| t.elapsed() > RETRY) {
            launched = Some(Instant::now());
            s.store(Err(if launch() { STARTING } else { NOT_INSTALLED }));
        }
        thread::sleep(Duration::from_millis(500));
    }
}

impl Helper {
    pub fn new() -> Self {
        let shared = Arc::new(Shared::default());
        // The driver and its modules read registers of Intel processors.
        if cfg!(target_arch = "aarch64") {
            shared.store(Err(NO_ARM));
            return Self(shared);
        }
        let weak = Arc::downgrade(&shared);
        thread::spawn(move || listen(&weak));
        Self(shared)
    }
}

impl Provider for Helper {
    fn sample(&mut self, out: &mut Sample) {
        let wanted = out.wants_any(&[CpuTemp, IgpuTemp, IgpuClock]);
        self.0.wanted.store(wanted, Ordering::Relaxed);
        if !wanted {
            return;
        }
        let last = *self.0.last.lock().unwrap_or_else(|e| e.into_inner());
        let (sample, reason) = match last {
            Some(Ok((at, sample))) if at.elapsed() < STALE => (sample, NO_DRIVER),
            Some(Err(reason)) => (Default::default(), reason),
            _ => (Default::default(), STARTING),
        };
        out.put(CpuTemp, sample.cpu_temp.map(f64::from), reason);
        // Keep the more useful explanation when there is no Intel GPU.
        if out.readings[IgpuLoad] != Reading::missing(ABSENT) {
            let reason = if sample.cpu_temp.is_some() {
                NO_FIELD
            } else {
                reason
            };
            out.put(IgpuTemp, sample.igpu_temp.map(f64::from), reason);
            out.put(IgpuClock, sample.igpu_mhz.map(f64::from), reason);
        }
    }
}
