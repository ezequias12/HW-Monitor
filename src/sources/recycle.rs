//! What the recycle bin holds, adding up every drive. Windows does the sum.
use super::Outlet;
use std::{ptr, time::Duration};
use windows_sys::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};

/// Emptying the bin from Explorer shows within this time. Windows may take a
/// while to count a big bin, which happens on this thread.
const EVERY: Duration = Duration::from_secs(3);
const MIB: f64 = 1024. * 1024.;
const GIB: f64 = MIB * 1024.;

/// Unknown until Windows answers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Recycle {
    pub items: Option<u64>,
    pub bytes: Option<u64>,
}

pub fn run(outlet: Outlet<Recycle>) {
    loop {
        outlet.publish(query());
        if !outlet.wait(EVERY) {
            break;
        }
    }
}

fn query() -> Recycle {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a null root asks for every drive, and cbSize tells Windows the
    // size of the structure it fills.
    let ok = unsafe { SHQueryRecycleBinW(ptr::null(), &mut info) } >= 0;
    let count = |n: i64| u64::try_from(n).ok().filter(|_| ok);
    Recycle {
        items: count(info.i64NumItems),
        bytes: count(info.i64Size),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Items,
    Size,
}

impl Key {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "items" => Some(Self::Items),
            "size" => Some(Self::Size),
            _ => None,
        }
    }

    /// The size goes in bytes, like the network and the disk.
    pub fn number(self, recycle: &Recycle) -> Option<f64> {
        match self {
            Self::Items => recycle.items,
            Self::Size => recycle.bytes,
        }
        .map(|n| n as f64)
    }

    pub fn text(self, recycle: &Recycle) -> Option<(String, String)> {
        let n = self.number(recycle)?;
        Some(match self {
            Self::Items => (format!("{n:.0}"), String::new()),
            Self::Size if n < GIB => (decimal(n / MIB), "MB".into()),
            Self::Size => (decimal(n / GIB), "GB".into()),
        })
    }
}

fn decimal(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_switches_to_gigabytes_and_unknown_stays_unknown() {
        let bin = Recycle {
            items: Some(35),
            bytes: Some(490_600_000),
        };
        assert_eq!(Key::Items.text(&bin), Some(("35".into(), String::new())));
        assert_eq!(Key::Size.text(&bin), Some(("467,9".into(), "MB".into())));
        let big = Recycle {
            bytes: Some(3 * 1024 * 1024 * 1024 / 2),
            ..bin
        };
        assert_eq!(Key::Size.text(&big), Some(("1,5".into(), "GB".into())));
        assert_eq!(Key::Size.number(&big), Some(1_610_612_736.));
        assert_eq!(Key::Items.text(&Recycle::default()), None);
        assert_eq!(Key::parse("items"), Some(Key::Items));
        assert_eq!(Key::parse("count"), None);
    }

    #[test]
    #[ignore = "reads the bin of this computer"]
    fn windows_answers() {
        let bin = query();
        assert!(bin.items.is_some() && bin.bytes.is_some(), "{bin:?}");
    }
}
