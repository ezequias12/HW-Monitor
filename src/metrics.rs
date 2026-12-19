//! The metric catalogue. Everything else (sensors, settings, panel, popup)
//! refers to these ids, so adding a metric starts here.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Cpu,
    Dgpu,
    Igpu,
    Memory,
    Disk,
    Network,
    System,
}

impl Section {
    pub const ALL: [Section; 7] = [
        Self::Cpu,
        Self::Dgpu,
        Self::Igpu,
        Self::Memory,
        Self::Disk,
        Self::Network,
        Self::System,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Dgpu => "GPU dedicada",
            Self::Igpu => "GPU integrada",
            Self::Memory => "Memoria",
            Self::Disk => "Disco",
            Self::Network => "Red",
            Self::System => "Sistema",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Dgpu => "GPU",
            Self::Igpu => "iGPU",
            Self::Memory => "RAM",
            other => other.title(),
        }
    }
}

/// How a value is formatted, scaled in its sparkline and coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Percent,
    Celsius,
    Megahertz,
    Watts,
    /// Bytes used out of a total.
    Bytes,
    BytesPerSecond,
    Text,
}

macro_rules! metrics {
    ($($id:ident $key:literal $label:literal $section:ident $kind:ident $on:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Metric { $($id),* }

        impl Metric {
            pub const ALL: &[Metric] = &[$(Self::$id),*];
            pub const COUNT: usize = Self::ALL.len();

            pub fn key(self) -> &'static str {
                match self { $(Self::$id => $key),* }
            }
            pub fn label(self) -> &'static str {
                match self { $(Self::$id => $label),* }
            }
            pub fn section(self) -> Section {
                match self { $(Self::$id => Section::$section),* }
            }
            pub fn kind(self) -> Kind {
                match self { $(Self::$id => Kind::$kind),* }
            }
            /// Mandatory metrics start enabled, optional ones disabled.
            pub fn default_on(self) -> bool {
                match self { $(Self::$id => $on),* }
            }
        }
    };
}

metrics! {
    CpuLoad "cpu.load" "Uso" Cpu Percent true;
    CpuTemp "cpu.temp" "Temperatura" Cpu Celsius true;
    CpuClock "cpu.clock" "Frecuencia" Cpu Megahertz false;
    CpuPower "cpu.power" "Consumo" Cpu Watts false;

    DgpuLoad "dgpu.load" "Uso" Dgpu Percent true;
    DgpuMemory "dgpu.memory" "VRAM" Dgpu Bytes true;
    DgpuTemp "dgpu.temp" "Temperatura" Dgpu Celsius true;
    DgpuClock "dgpu.clock" "Frecuencia" Dgpu Megahertz true;
    DgpuPower "dgpu.power" "Consumo" Dgpu Watts false;
    DgpuFan "dgpu.fan" "Ventilador" Dgpu Percent false;
    DgpuMemoryClock "dgpu.memory_clock" "Frec. memoria" Dgpu Megahertz false;
    DgpuLimit "dgpu.limit" "Límite activo" Dgpu Text false;

    IgpuLoad "igpu.load" "Uso" Igpu Percent true;
    IgpuMemory "igpu.memory" "Mem. compartida" Igpu Bytes true;
    IgpuTemp "igpu.temp" "Temperatura" Igpu Celsius true;
    IgpuClock "igpu.clock" "Frecuencia" Igpu Megahertz true;
    IgpuPower "igpu.power" "Consumo" Igpu Watts false;

    Ram "memory.ram" "RAM" Memory Bytes true;
    Commit "memory.commit" "Comprometida" Memory Bytes false;

    DiskRead "disk.read" "Lectura" Disk BytesPerSecond false;
    DiskWrite "disk.write" "Escritura" Disk BytesPerSecond false;
    DiskFree "disk.free" "Espacio libre" Disk Text false;
    DiskUsed "disk.used" "Disco del sistema" Disk Bytes false;

    NetDown "net.down" "Bajada" Network BytesPerSecond false;
    NetUp "net.up" "Subida" Network BytesPerSecond false;

    TopCpu "system.top_cpu" "Top CPU" System Text false;
    TopGpu "system.top_gpu" "Top GPU" System Text false;
    TopRam "system.top_ram" "Top RAM" System Text false;
    Uptime "system.uptime" "Encendida hace" System Text false;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    Value(f64),
    Used {
        used: f64,
        total: f64,
    },
    Text(String),
    /// Shown as "N/D" with this explanation.
    Missing(String),
}

impl Reading {
    pub fn missing(reason: impl Into<String>) -> Self {
        Self::Missing(reason.into())
    }

    /// The number that is plotted and compared with the thresholds. Usage out
    /// of a total is expressed as a percentage.
    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Value(v) => Some(*v),
            Self::Used { used, total } if *total > 0. => Some(used / total * 100.),
            _ => None,
        }
    }
}

/// A fixed table with one slot per metric.
#[derive(Clone, Debug, PartialEq)]
pub struct Table<T>(Vec<T>);

impl<T: Clone> Table<T> {
    pub fn filled(value: T) -> Self {
        Self(vec![value; Metric::COUNT])
    }
}

impl Table<bool> {
    /// Metrics that are on in either table.
    pub fn or(&self, other: &Self) -> Self {
        Self(self.0.iter().zip(&other.0).map(|(a, b)| *a || *b).collect())
    }
}

impl<T> std::ops::Index<Metric> for Table<T> {
    type Output = T;
    fn index(&self, m: Metric) -> &T {
        &self.0[m as usize]
    }
}

impl<T> std::ops::IndexMut<Metric> for Table<T> {
    fn index_mut(&mut self, m: Metric) -> &mut T {
        &mut self.0[m as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_usage_becomes_a_percentage() {
        let keys: std::collections::HashSet<_> = Metric::ALL.iter().map(|m| m.key()).collect();
        assert_eq!(keys.len(), Metric::COUNT);
        assert_eq!(
            Reading::Used {
                used: 1.,
                total: 4.
            }
            .number(),
            Some(25.)
        );
        assert_eq!(
            Reading::Used {
                used: 1.,
                total: 0.
            }
            .number(),
            None
        );
        assert_eq!(Reading::missing("x").number(), None);
    }
}
