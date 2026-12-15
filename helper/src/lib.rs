//! Wire format shared by the elevated helper and the unprivileged app.
//!
//! The helper only ever writes. There is no request type on purpose: nothing
//! the app (or an impostor) sends can reach the kernel driver.

pub const PIPE: &str = r"\\.\pipe\hw-monitor.sensors.v1";
pub const TASK: &str = "HW Monitor Sensors";
const MAGIC: u32 = 0x314d_5748; // "HWM1"
const FIELDS: usize = 3;
pub const SIZE: usize = 8 + FIELDS * 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// CPU package temperature in Celsius.
    pub cpu_temp: Option<f32>,
    /// Integrated GPU temperature in Celsius.
    pub igpu_temp: Option<f32>,
    /// Integrated GPU clock in MHz. Zero while the GPU sleeps.
    pub igpu_mhz: Option<f32>,
}

impl Sample {
    pub fn encode(&self) -> [u8; SIZE] {
        let mut out = [0; SIZE];
        let mut flags = 0u32;
        for (i, value) in [self.cpu_temp, self.igpu_temp, self.igpu_mhz]
            .into_iter()
            .enumerate()
        {
            flags |= (value.is_some() as u32) << i;
            out[8 + i * 4..12 + i * 4].copy_from_slice(&value.unwrap_or(0.).to_le_bytes());
        }
        out[..4].copy_from_slice(&MAGIC.to_le_bytes());
        out[4..8].copy_from_slice(&flags.to_le_bytes());
        out
    }

    /// Returns `None` for anything that is not a helper message. Implausible
    /// values are dropped one by one.
    pub fn decode(data: &[u8; SIZE]) -> Option<Self> {
        let word = |i: usize| <[u8; 4]>::try_from(&data[i * 4..i * 4 + 4]).unwrap();
        if u32::from_le_bytes(word(0)) != MAGIC {
            return None;
        }
        let flags = u32::from_le_bytes(word(1));
        let field = |i: usize, max: f32| {
            let v = f32::from_le_bytes(word(2 + i));
            (flags & 1 << i != 0 && (0. ..=max).contains(&v)).then_some(v)
        };
        Some(Self {
            cpu_temp: field(0, 150.),
            igpu_temp: field(1, 150.),
            igpu_mhz: field(2, 5000.),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_survive_the_round_trip() {
        for s in [
            Sample::default(),
            Sample {
                cpu_temp: Some(41.),
                ..Default::default()
            },
            Sample {
                cpu_temp: Some(41.),
                igpu_temp: Some(39.),
                igpu_mhz: Some(0.),
            },
        ] {
            assert_eq!(Sample::decode(&s.encode()), Some(s));
        }
    }

    #[test]
    fn foreign_or_absurd_data_is_rejected() {
        assert_eq!(Sample::decode(&[7; SIZE]), None);
        let hot = Sample {
            cpu_temp: Some(9e9),
            igpu_temp: Some(-1.),
            igpu_mhz: Some(f32::NAN),
        };
        assert_eq!(Sample::decode(&hot.encode()), Some(Sample::default()));
    }
}
