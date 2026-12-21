//! NVIDIA GPU through NVML, which ships with the driver. Loaded at run time so
//! the app also starts on machines without it.
use super::{Provider, Sample};
use crate::metrics::{
    Metric::{
        self, DgpuClock, DgpuFan, DgpuLimit, DgpuLoad, DgpuMemory, DgpuMemoryClock, DgpuPower,
        DgpuTemp,
    },
    Reading, Section,
};
use std::{
    ffi::{CStr, c_char, c_void},
    mem, ptr,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::FreeLibrary,
    System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
};

const METRICS: [Metric; 8] = [
    DgpuLoad,
    DgpuMemory,
    DgpuTemp,
    DgpuClock,
    DgpuPower,
    DgpuFan,
    DgpuMemoryClock,
    DgpuLimit,
];
const RETRY: Duration = Duration::from_secs(30);
pub const ABSENT: &str = "GPU NVIDIA o su driver no detectados";

type Device = *mut c_void;
type Status = u32;
type GetU32 = unsafe extern "C" fn(Device, *mut u32) -> Status;
type GetTyped = unsafe extern "C" fn(Device, u32, *mut u32) -> Status;

#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default)]
struct MemoryV2 {
    version: u32,
    total: u64,
    reserved: u64,
    free: u64,
    used: u64,
}

struct Nvml {
    library: *mut c_void,
    device: Device,
    name: String,
    shutdown: unsafe extern "C" fn() -> Status,
    utilization: unsafe extern "C" fn(Device, *mut Utilization) -> Status,
    memory: unsafe extern "C" fn(Device, *mut MemoryV2) -> Status,
    temperature: GetTyped,
    clock: GetTyped,
    power: GetU32,
    fan: GetU32,
    limits: unsafe extern "C" fn(Device, *mut u64) -> Status,
}

// SAFETY: NVML is thread safe and the handles are only used by the worker.
unsafe impl Send for Nvml {}

/// # Safety
/// `T` must be the function pointer type that NVML documents for `name`.
unsafe fn symbol<T: Copy>(library: *mut c_void, name: &CStr) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<usize>()) };
    // SAFETY: the library is loaded and the name is NUL terminated.
    let address = unsafe { GetProcAddress(library, name.as_ptr().cast()) }?;
    // SAFETY: both are pointer-sized, the caller vouches for the signature.
    Some(unsafe { mem::transmute_copy(&address) })
}

impl Nvml {
    fn open() -> Option<Self> {
        let name: Vec<u16> = "nvml.dll".encode_utf16().chain([0]).collect();
        // SAFETY: restricted to System32, so a planted DLL is not picked up.
        let library =
            unsafe { LoadLibraryExW(name.as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        if library.is_null() {
            return None;
        }
        // SAFETY: the signatures match nvml.h.
        let opened = unsafe { Self::bind(library) };
        if opened.is_none() {
            // SAFETY: nothing from the library is in use.
            unsafe { FreeLibrary(library) };
        }
        opened
    }

    unsafe fn bind(library: *mut c_void) -> Option<Self> {
        // SAFETY: see `open`.
        unsafe {
            let init: unsafe extern "C" fn() -> Status = symbol(library, c"nvmlInit_v2")?;
            let by_index: unsafe extern "C" fn(u32, *mut Device) -> Status =
                symbol(library, c"nvmlDeviceGetHandleByIndex_v2")?;
            let mut nvml = Self {
                library,
                device: ptr::null_mut(),
                name: String::new(),
                shutdown: symbol(library, c"nvmlShutdown")?,
                utilization: symbol(library, c"nvmlDeviceGetUtilizationRates")?,
                memory: symbol(library, c"nvmlDeviceGetMemoryInfo_v2")?,
                temperature: symbol(library, c"nvmlDeviceGetTemperature")?,
                clock: symbol(library, c"nvmlDeviceGetClockInfo")?,
                power: symbol(library, c"nvmlDeviceGetPowerUsage")?,
                fan: symbol(library, c"nvmlDeviceGetFanSpeed")?,
                limits: symbol(library, c"nvmlDeviceGetCurrentClocksThrottleReasons")?,
            };
            if init() != 0 {
                return None;
            }
            if by_index(0, &mut nvml.device) != 0 {
                (nvml.shutdown)();
                return None;
            }
            let name: unsafe extern "C" fn(Device, *mut c_char, u32) -> Status =
                symbol(library, c"nvmlDeviceGetName")?;
            let mut text = [0; 96];
            if name(nvml.device, text.as_mut_ptr(), text.len() as u32) == 0 {
                nvml.name = CStr::from_ptr(text.as_ptr()).to_string_lossy().into_owned();
            }
            Some(nvml)
        }
    }

    fn close(self) {
        // SAFETY: consumes the only user of the library.
        unsafe {
            (self.shutdown)();
            FreeLibrary(self.library);
        }
    }

    fn get(&self, f: GetU32) -> Option<f64> {
        let mut v = 0;
        // SAFETY: the device handle is valid until `close`.
        (unsafe { f(self.device, &mut v) } == 0).then_some(v as f64)
    }

    fn typed(&self, f: GetTyped, kind: u32) -> Option<f64> {
        let mut v = 0;
        // SAFETY: as above.
        (unsafe { f(self.device, kind, &mut v) } == 0).then_some(v as f64)
    }

    fn load(&self) -> Option<f64> {
        let mut v = Utilization::default();
        // SAFETY: as above.
        (unsafe { (self.utilization)(self.device, &mut v) } == 0).then_some(v.gpu as f64)
    }

    fn vram(&self) -> Option<(f64, f64)> {
        let mut v = MemoryV2 {
            version: size_of::<MemoryV2>() as u32 | 2 << 24,
            ..Default::default()
        };
        // SAFETY: as above, with the version field the API requires.
        (unsafe { (self.memory)(self.device, &mut v) } == 0)
            .then_some((v.used as f64, v.total as f64))
    }

    fn limit(&self) -> Option<&'static str> {
        let mut v = 0;
        // SAFETY: as above.
        (unsafe { (self.limits)(self.device, &mut v) } == 0).then(|| limit_name(v))
    }
}

/// Most severe active reason first.
fn limit_name(mask: u64) -> &'static str {
    const REASONS: [(u64, &str); 6] = [
        (0x40 | 0x20, "Temperatura"),
        (0x80, "Freno externo"),
        (0x08, "Hardware"),
        (0x04, "Consumo"),
        (0x02, "Frecuencia fijada"),
        (0x01, "Reposo"),
    ];
    REASONS
        .iter()
        .find(|(bits, _)| mask & bits != 0)
        .map_or("Ninguno", |(_, name)| name)
}

pub struct Nvidia {
    nvml: Option<Nvml>,
    retry: Instant,
}

impl Nvidia {
    pub fn new() -> Self {
        Self {
            nvml: Nvml::open(),
            retry: Instant::now() + RETRY,
        }
    }
}

impl Provider for Nvidia {
    fn name(&self) -> Option<(Section, String)> {
        Some((Section::Dgpu, self.nvml.as_ref()?.name.clone()))
    }

    fn sample(&mut self, out: &mut Sample) {
        if !out.wants_any(&METRICS) {
            return;
        }
        // Also recovers after a driver update replaces the running driver.
        if self.nvml.is_none() && Instant::now() >= self.retry {
            *self = Self::new();
        }
        let Some(n) = &self.nvml else {
            for m in METRICS {
                out.put(m, None, ABSENT);
            }
            return;
        };
        let reason = "El driver NVIDIA no informa este dato";
        let temperature = n.typed(n.temperature, 0);
        out.put(DgpuTemp, temperature, reason);
        out.put(DgpuLoad, n.load(), reason);
        out.set(
            DgpuMemory,
            n.vram().map_or_else(
                || Reading::missing(reason),
                |(used, total)| Reading::Used { used, total },
            ),
        );
        out.put(DgpuClock, n.typed(n.clock, 0), reason);
        if out.wants(DgpuMemoryClock) {
            out.put(DgpuMemoryClock, n.typed(n.clock, 2), reason);
        }
        if out.wants(DgpuPower) {
            out.put(DgpuPower, n.get(n.power).map(|mw| mw / 1000.), reason);
        }
        if out.wants(DgpuFan) {
            out.put(DgpuFan, n.get(n.fan), reason);
        }
        if out.wants(DgpuLimit) {
            out.set(
                DgpuLimit,
                n.limit()
                    .map_or_else(|| Reading::missing(reason), |s| Reading::Text(s.into())),
            );
        }
        if temperature.is_none()
            && let Some(lost) = self.nvml.take()
        {
            lost.close();
            self.retry = Instant::now() + RETRY;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heat_outranks_other_limits() {
        assert_eq!(limit_name(0), "Ninguno");
        assert_eq!(limit_name(0x1), "Reposo");
        assert_eq!(limit_name(0x20 | 0x4), "Temperatura");
    }

    #[test]
    fn structures_match_the_c_layout() {
        assert_eq!(size_of::<MemoryV2>(), 40);
        assert_eq!(size_of::<Utilization>(), 8);
    }
}
