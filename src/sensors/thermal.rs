//! ACPI thermal zone fallback for ARM64 systems without a hardware sensor helper.
//! Exposes the hottest active zone reported by Windows performance counters.
#[cfg(target_arch = "aarch64")]
use super::pdh;

#[cfg(any(target_arch = "aarch64", test))]
fn max_celsius(samples: &[(String, f64)]) -> Option<f64> {
    samples
        .iter()
        .filter(|(_, raw)| *raw > 0.)
        .map(|(_, raw)| raw / 10. - 273.15)
        .filter(|c| (0. ..=150.).contains(c))
        .reduce(f64::max)
}

#[cfg(target_arch = "aarch64")]
struct Query {
    pdh: pdh::Query,
    zones: Option<pdh::Counter>,
}

#[cfg(target_arch = "aarch64")]
impl Query {
    fn open() -> Option<Self> {
        let pdh = pdh::Query::open()?;
        let zones = pdh.add(r"\Thermal Zone Information(*)\High Precision Temperature");
        pdh.collect();
        Some(Self { pdh, zones })
    }
}

#[cfg(target_arch = "aarch64")]
#[derive(Default)]
pub struct Thermal(Option<Query>);

#[cfg(target_arch = "aarch64")]
impl Thermal {
    pub fn max_temp(&mut self) -> Option<f64> {
        if self.0.is_none() {
            self.0 = Query::open();
        }
        let q = self.0.as_ref()?;
        q.pdh.collect();
        let samples = q.pdh.values(q.zones)?;
        max_celsius(&samples)
    }

    pub fn close(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::max_celsius;

    #[test]
    fn picks_hottest_valid_zone_and_ignores_inactive_or_outliers() {
        let samples = [
            (r"\_SB.TZ00".into(), 0.),
            (r"\_SB.TZ11".into(), 3195.),
            (r"\_SB.TZ34".into(), 3243.),
            (r"\_SB.TZ99".into(), 3211.),
            (r"\_SB.BAD".into(), 5000.),
            (r"\_SB.COLD".into(), 100.),
        ];
        let max = max_celsius(&samples).unwrap();
        assert!((max - 51.15).abs() < 0.01, "got {max}");
    }

    #[test]
    fn returns_none_when_no_valid_zones_exist() {
        assert_eq!(max_celsius(&[]), None);
        assert_eq!(max_celsius(&[(r"\_SB.TZ00".into(), 0.)]), None);
    }
}
