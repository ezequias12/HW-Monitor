use super::{Provider, Sample};
use crate::metrics::{Metric::Uptime, Reading};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;

pub struct System;

pub fn duration(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, _) => format!("{hours} h {minutes:02} min"),
        _ => format!("{days} d {hours} h {minutes:02} min"),
    }
}

impl Provider for System {
    fn sample(&mut self, out: &mut Sample) {
        if out.wants(Uptime) {
            // SAFETY: no arguments and no failure mode.
            let ms = unsafe { GetTickCount64() };
            out.set(Uptime, Reading::Text(duration(ms / 1000)));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn durations_drop_empty_units() {
        assert_eq!(super::duration(300), "5 min");
        assert_eq!(super::duration(3 * 3600 + 120), "3 h 02 min");
        assert_eq!(super::duration(90_000), "1 d 1 h 00 min");
    }
}
