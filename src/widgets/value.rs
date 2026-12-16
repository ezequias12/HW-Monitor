//! Data that a skin can show: hardware metrics and the local time.
use crate::{
    metrics::{Metric, Section},
    settings::Settings,
    state::State,
};
use std::time::Instant;
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Time {
    Hour,
    Hour12,
    Minute,
    Second,
    AmPm,
    Weekday,
    WeekdayShort,
    Day,
    Month,
    MonthShort,
    MonthNumber,
    Year,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Metric(Metric),
    /// Hardware model behind a section.
    Name(Section),
    Time(Time),
}

/// The local time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub year: u16,
    /// From 1.
    pub month: u16,
    pub day: u16,
    /// Sunday is 0.
    pub weekday: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millisecond: u16,
}

impl Clock {
    pub fn now() -> Self {
        let mut t = SYSTEMTIME::default();
        // SAFETY: writes one SYSTEMTIME.
        unsafe { GetLocalTime(&mut t) };
        Self {
            year: t.wYear,
            month: t.wMonth,
            day: t.wDay,
            weekday: t.wDayOfWeek,
            hour: t.wHour,
            minute: t.wMinute,
            second: t.wSecond,
            millisecond: t.wMilliseconds,
        }
    }
}

/// Everything a widget may show, at one moment.
pub struct Data<'a> {
    pub state: &'a State,
    pub settings: &'a Settings,
    pub clock: Clock,
    pub now: Instant,
}

/// A text with data in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Template(Vec<Part>);

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
}
