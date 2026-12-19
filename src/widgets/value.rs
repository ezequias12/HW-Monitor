//! Data that a skin can show: hardware metrics and the local time.
use super::expr::Expr;
use crate::{
    metrics::{Kind, Metric, Section},
    settings::Settings,
    sources::{self, Live},
    state::State,
    view,
};
use std::time::Instant;
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

const MISSING: &str = "N/D";

/// From Sunday, like `Clock::weekday`.
pub const WEEKDAYS: [&str; 7] = [
    "domingo",
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
];

const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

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
    /// Monday is 1 and Sunday 7, like `%u`.
    WeekdayNumber,
    /// Day of the year, from 1, like `%j`.
    YearDay,
    /// 365 or 366.
    YearDays,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Battery {
    Percent,
    Present,
    Charging,
    Plugged,
    Status,
    Remaining,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Metric(Metric),
    /// Hardware model behind a section.
    Name(Section),
    Time(Time),
    /// Battery and AC power status.
    Battery(Battery),
    /// Music, sound or weather.
    Live(sources::Key),
}

impl Key {
    /// "cpu.load", "cpu.name", "time.hour"...
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "cpu.name" => Self::Name(Section::Cpu),
            "dgpu.name" => Self::Name(Section::Dgpu),
            "igpu.name" => Self::Name(Section::Igpu),
            "time.hour" => Self::Time(Time::Hour),
            "time.hour12" => Self::Time(Time::Hour12),
            "time.minute" => Self::Time(Time::Minute),
            "time.second" => Self::Time(Time::Second),
            "time.ampm" => Self::Time(Time::AmPm),
            "time.weekday" => Self::Time(Time::Weekday),
            "time.weekday_short" => Self::Time(Time::WeekdayShort),
            "time.day" => Self::Time(Time::Day),
            "time.month" => Self::Time(Time::Month),
            "time.month_short" => Self::Time(Time::MonthShort),
            "time.month_number" => Self::Time(Time::MonthNumber),
            "time.year" => Self::Time(Time::Year),
            "time.weekday_number" => Self::Time(Time::WeekdayNumber),
            "time.yday" => Self::Time(Time::YearDay),
            "time.year_days" => Self::Time(Time::YearDays),
            "battery.percent" => Self::Battery(Battery::Percent),
            "battery.present" => Self::Battery(Battery::Present),
            "battery.charging" => Self::Battery(Battery::Charging),
            "battery.plugged" => Self::Battery(Battery::Plugged),
            "battery.status" => Self::Battery(Battery::Status),
            "battery.remaining" => Self::Battery(Battery::Remaining),
            _ => match sources::Key::parse(name) {
                Some(key) => Self::Live(key),
                None => Self::Metric(Metric::ALL.iter().copied().find(|m| m.key() == name)?),
            },
        })
    }

    /// The name of a datum that is a number. Errors are in Spanish and leave the
    /// location to the caller.
    pub fn numeric(name: &str) -> Result<Self, String> {
        let key = Self::parse(name).ok_or_else(|| format!("dato desconocido `{name}`"))?;
        let numeric = match key {
            Self::Metric(metric) => metric.kind() != Kind::Text,
            Self::Name(_) => false,
            Self::Live(key) => key.numeric(),
            Self::Time(time) => !matches!(
                time,
                Time::AmPm | Time::Weekday | Time::WeekdayShort | Time::Month | Time::MonthShort
            ),
            Self::Battery(battery) => !matches!(battery, Battery::Status | Battery::Remaining),
        };
        if numeric {
            Ok(key)
        } else {
            Err(format!("`{name}` no es un dato numérico"))
        }
    }

    /// The number behind a bar. Hours and minutes carry their fraction so that
    /// the bar advances smoothly.
    pub fn number(self, data: &Data) -> Option<f64> {
        let c = &data.clock;
        let with_fraction =
            |whole: u16, sixtieths: u16| f64::from(whole) + f64::from(sixtieths) / 60.;
        match self {
            Self::Metric(m) => data.state.readings[m].number(),
            Self::Name(_) => None,
            Self::Live(key) => key.number(data.live),
            Self::Time(time) => match time {
                Time::Hour => Some(with_fraction(c.hour, c.minute)),
                Time::Hour12 => Some(with_fraction(c.hour % 12, c.minute)),
                Time::Minute => Some(with_fraction(c.minute, c.second)),
                Time::Second => Some(c.second.into()),
                Time::Day => Some(c.day.into()),
                Time::MonthNumber => Some(c.month.into()),
                Time::Year => Some(c.year.into()),
                Time::WeekdayNumber => Some(c.weekday_number().into()),
                Time::YearDay => Some(c.year_day().into()),
                Time::YearDays => Some(c.year_days().into()),
                Time::AmPm
                | Time::Weekday
                | Time::WeekdayShort
                | Time::Month
                | Time::MonthShort => None,
            },
            Self::Battery(battery) => data.power.number(battery),
        }
    }

    /// Natural scale: minimum and maximum.
    pub fn range(self) -> Option<(f64, f64)> {
        match self {
            Self::Metric(m) => match m.kind() {
                Kind::Percent | Kind::Bytes | Kind::Celsius => Some((0., 100.)),
                _ => None,
            },
            Self::Time(Time::Second | Time::Minute) => Some((0., 60.)),
            Self::Time(Time::Hour) => Some((0., 24.)),
            Self::Time(Time::Hour12) => Some((0., 12.)),
            Self::Battery(Battery::Percent) => Some((0., 100.)),
            Self::Live(key) => key.range(),
            _ => None,
        }
    }

    /// Value, unit and remark, like `view::text`.
    fn text(self, data: &Data) -> (String, String, String) {
        let value = match self {
            Self::Metric(m) => {
                return view::text(m, &data.state.readings[m], data.settings.fahrenheit);
            }
            Self::Name(section) => match data.state.name(section) {
                "" => MISSING.into(),
                name => name.into(),
            },
            Self::Time(time) => time.text(&data.clock),
            Self::Battery(battery) => return data.power.text(battery),
            Self::Live(key) => {
                let (value, unit) = key
                    .text(data.live, data.settings.fahrenheit)
                    .unwrap_or_else(|| (MISSING.into(), String::new()));
                return (value, unit, String::new());
            }
        };
        (value, String::new(), String::new())
    }
}

impl Time {
    fn text(self, c: &Clock) -> String {
        let weekday = WEEKDAYS[usize::from(c.weekday)];
        let month = MONTHS[usize::from(c.month) - 1];
        // By characters: "mié" and "sáb" are longer in bytes.
        let short = |name: &str| name.chars().take(3).collect();
        match self {
            Self::Hour => format!("{:02}", c.hour),
            Self::Hour12 => match c.hour % 12 {
                0 => "12".into(),
                hour => hour.to_string(),
            },
            Self::Minute => format!("{:02}", c.minute),
            Self::Second => format!("{:02}", c.second),
            Self::AmPm => if c.hour < 12 { "AM" } else { "PM" }.into(),
            Self::Weekday => weekday.into(),
            Self::WeekdayShort => short(weekday),
            Self::Day => c.day.to_string(),
            Self::Month => month.into(),
            Self::MonthShort => short(month),
            Self::MonthNumber => c.month.to_string(),
            Self::Year => c.year.to_string(),
            Self::WeekdayNumber => c.weekday_number().to_string(),
            Self::YearDay => c.year_day().to_string(),
            Self::YearDays => c.year_days().to_string(),
        }
    }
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
    fn weekday_number(&self) -> u16 {
        if self.weekday == 0 { 7 } else { self.weekday }
    }

    fn leap(&self) -> bool {
        self.year.is_multiple_of(4)
            && (!self.year.is_multiple_of(100) || self.year.is_multiple_of(400))
    }

    fn year_days(&self) -> u16 {
        if self.leap() { 366 } else { 365 }
    }

    fn year_day(&self) -> u16 {
        const BEFORE: [u16; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
        let month = usize::from(self.month.clamp(1, 12)) - 1;
        BEFORE[month] + self.day + u16::from(self.leap() && month >= 2)
    }

    /// Local seconds since the year 1 began, for things that change every
    /// so many seconds and have to agree after a restart.
    pub fn seconds(&self) -> u64 {
        let before = u64::from(self.year.max(1)) - 1;
        let days =
            before * 365 + before / 4 - before / 100 + before / 400 + u64::from(self.year_day())
                - 1;
        let time = u64::from(self.hour) * 3600 + u64::from(self.minute) * 60;
        days * 86400 + time + u64::from(self.second)
    }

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

/// Battery and AC power status from Windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Power {
    pub present: bool,
    pub percent: Option<u8>,
    pub charging: bool,
    pub plugged: bool,
    pub remaining_secs: Option<u32>,
}

impl Power {
    pub fn now() -> Self {
        #[repr(C)]
        #[derive(Default)]
        struct SystemPowerStatus {
            ac_line_status: u8,
            battery_flag: u8,
            battery_life_percent: u8,
            system_status_flag: u8,
            battery_life_time: u32,
            battery_full_life_time: u32,
        }
        unsafe extern "system" {
            fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
        }
        let mut raw = SystemPowerStatus::default();
        // SAFETY: writes one SYSTEM_POWER_STATUS struct owned by this frame.
        if unsafe { GetSystemPowerStatus(&mut raw) } == 0 {
            return Self::default();
        }
        let present = raw.battery_flag & 128 == 0 && raw.battery_life_percent <= 100;
        Self {
            present,
            percent: present.then_some(raw.battery_life_percent),
            charging: present && raw.battery_flag & 8 != 0,
            plugged: raw.ac_line_status == 1,
            remaining_secs: (present && raw.battery_life_time != u32::MAX)
                .then_some(raw.battery_life_time),
        }
    }

    fn number(self, key: Battery) -> Option<f64> {
        match key {
            Battery::Percent => self.percent.map(f64::from),
            Battery::Present => Some(if self.present { 1. } else { 0. }),
            Battery::Charging => Some(if self.charging { 1. } else { 0. }),
            Battery::Plugged => Some(if self.plugged { 1. } else { 0. }),
            Battery::Status | Battery::Remaining => None,
        }
    }

    fn text(self, key: Battery) -> (String, String, String) {
        let plain = |s: String| (s, String::new(), String::new());
        match key {
            Battery::Percent => match self.percent {
                Some(p) => (p.to_string(), "%".into(), String::new()),
                None => plain(MISSING.into()),
            },
            Battery::Present => plain(if self.present { "1" } else { "0" }.into()),
            Battery::Charging => plain(if self.charging { "1" } else { "0" }.into()),
            Battery::Plugged => plain(if self.plugged { "1" } else { "0" }.into()),
            Battery::Status => plain(
                match (self.present, self.charging, self.plugged) {
                    (false, _, _) => "Corriente alterna",
                    (true, true, _) => "Cargando",
                    (true, false, true) => "Conectada",
                    (true, false, false) => "En batería",
                }
                .into(),
            ),
            Battery::Remaining => plain(match self.remaining_secs {
                Some(secs) if secs >= 3600 => {
                    format!("{} h {} min", secs / 3600, (secs % 3600) / 60)
                }
                Some(secs) if secs >= 60 => format!("{} min", secs / 60),
                Some(_) => "< 1 min".into(),
                None if self.plugged => "Conectada".into(),
                None => MISSING.into(),
            }),
        }
    }
}

/// Everything a widget may show, at one moment.
pub struct Data<'a> {
    pub state: &'a State,
    pub settings: &'a Settings,
    pub live: &'a Live,
    pub clock: Clock,
    pub power: Power,
    pub now: Instant,
}

/// A text with data in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Template(Vec<Part>);

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
    Value { key: Key, format: Format },
    Result { expr: Expr, decimals: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    /// Value and unit.
    Full,
    Value,
    Unit,
    Detail,
    Upper,
    Title,
    /// Value alone, with a leading zero when it is a single digit, like `%d` in strftime.
    Pad,
    /// Text before the tab of a line, from 0.
    Left(usize),
    /// Text after the tab of a line, from 0.
    Right(usize),
}

impl Format {
    fn parse(name: &str) -> Option<Self> {
        let line = |digits: &str| match digits.as_bytes() {
            [digit @ b'1'..=b'9'] => Some(usize::from(digit - b'1')),
            _ => None,
        };
        Some(match name {
            "value" => Self::Value,
            "unit" => Self::Unit,
            "detail" => Self::Detail,
            "upper" => Self::Upper,
            "title" => Self::Title,
            "pad" => Self::Pad,
            _ => {
                if let Some(digits) = name.strip_prefix("left") {
                    Self::Left(line(digits)?)
                } else {
                    Self::Right(line(name.strip_prefix("right")?)?)
                }
            }
        })
    }

    fn apply(self, (value, unit, detail): (String, String, String)) -> String {
        match self {
            Self::Value => return value,
            Self::Unit => return unit,
            Self::Detail => return detail,
            Self::Pad if value.len() == 1 && value.as_bytes()[0].is_ascii_digit() => {
                return format!("0{value}");
            }
            Self::Pad => return value,
            _ => {}
        }
        let full = if unit.is_empty() {
            value
        } else {
            format!("{value} {unit}")
        };
        let cells = |line: usize| {
            let line = full.lines().nth(line).unwrap_or("");
            line.split_once('\t').unwrap_or((line, ""))
        };
        match self {
            Self::Upper => full.to_uppercase(),
            Self::Title => {
                let mut rest = full.chars();
                rest.next()
                    .map(|first| first.to_uppercase().chain(rest).collect())
                    .unwrap_or_default()
            }
            Self::Left(line) => cells(line).0.into(),
            Self::Right(line) => cells(line).1.into(),
            _ => full,
        }
    }
}

impl Part {
    /// Parses what goes between braces.
    fn parse(inside: &str) -> Result<Self, String> {
        if let Some(calculation) = inside.trim_start().strip_prefix('=') {
            return Self::calculation(calculation);
        }
        let (name, format) = match inside.split_once(':') {
            Some((name, format)) => (name.trim(), Some(format.trim())),
            None => (inside.trim(), None),
        };
        let key = Key::parse(name).ok_or_else(|| format!("dato desconocido `{name}`"))?;
        let format = match format {
            Some(format) => Format::parse(format)
                .ok_or_else(|| format!("formato desconocido `{format}` en `{}`", inside.trim()))?,
            None => Format::Full,
        };
        Ok(Self::Value { key, format })
    }

    /// Parses what follows the `=`.
    fn calculation(text: &str) -> Result<Self, String> {
        let (calculation, decimals) = text.rsplit_once(':').unwrap_or((text, "0"));
        let expr = Expr::parse(calculation)?;
        match decimals.trim().as_bytes() {
            [digit @ b'0'..=b'6'] => Ok(Self::Result {
                expr,
                decimals: usize::from(digit - b'0'),
            }),
            _ => Err(format!(
                "formato desconocido `{}` en `={}`: un cálculo lleva de 0 a 6 decimales",
                decimals.trim(),
                text.trim_end()
            )),
        }
    }
}

/// With a decimal comma, like the rest of the numbers.
fn decimal(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}").replace('.', ",");
    match text.strip_prefix('-') {
        // What was rounded to zero has no sign.
        Some(zero) if !zero.contains(|c| matches!(c, '1'..='9')) => zero.into(),
        _ => text,
    }
}

impl Template {
    /// Errors are in Spanish and leave the location to the caller.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut parts = Vec::new();
        let mut literal = String::new();
        let mut rest = text;
        while let Some(at) = rest.find(['{', '}']) {
            literal.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some(after) = rest.strip_prefix("{{") {
                literal.push('{');
                rest = after;
            } else if let Some(after) = rest.strip_prefix("}}") {
                literal.push('}');
                rest = after;
            } else if let Some(after) = rest.strip_prefix('{') {
                let (inside, after) = after
                    .split_once('}')
                    // Another opening brace means that this one was left open.
                    .filter(|(inside, _)| !inside.contains('{'))
                    .ok_or("falta cerrar una llave")?;
                if !literal.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut literal)));
                }
                parts.push(Part::parse(inside)?);
                rest = after;
            } else {
                return Err("llave de cierre sin abrir".into());
            }
        }
        literal.push_str(rest);
        if !literal.is_empty() {
            parts.push(Part::Text(literal));
        }
        Ok(Self(parts))
    }

    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.0.iter().flat_map(|part| {
            let (key, expr) = match part {
                Part::Text(_) => (None, None),
                Part::Value { key, .. } => (Some(*key), None),
                Part::Result { expr, .. } => (None, Some(expr)),
            };
            key.into_iter().chain(expr.into_iter().flat_map(Expr::keys))
        })
    }

    pub fn render(&self, data: &Data) -> String {
        self.0
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.clone(),
                Part::Value { key, format } => format.apply(key.text(data)),
                Part::Result { expr, decimals } => expr
                    .value(data)
                    .map_or_else(|| MISSING.into(), |value| decimal(value, *decimals)),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::Reading;

    const GIB: f64 = 1024. * 1024. * 1024.;

    /// Tuesday.
    const CLOCK: Clock = Clock {
        year: 2026,
        month: 12,
        day: 15,
        weekday: 2,
        hour: 14,
        minute: 5,
        second: 9,
        millisecond: 0,
    };

    fn with_data<T>(state: &State, clock: Clock, run: impl FnOnce(&Data) -> T) -> T {
        run(&Data {
            state,
            settings: &Settings::default(),
            live: &Live::default(),
            clock,
            power: Power::default(),
            now: Instant::now(),
        })
    }

    fn render(state: &State, text: &str) -> String {
        let template = Template::parse(text).unwrap();
        with_data(state, CLOCK, |data| template.render(data))
    }

    fn render_at(clock: Clock, text: &str) -> String {
        let template = Template::parse(text).unwrap();
        with_data(&State::new(), clock, |data| template.render(data))
    }

    fn number(key: &str, clock: Clock) -> Option<f64> {
        let key = Key::parse(key).unwrap();
        with_data(&State::new(), clock, |data| key.number(data))
    }

    fn close(value: Option<f64>, expected: f64) -> bool {
        value.is_some_and(|v| (v - expected).abs() < 1e-9)
    }

    #[test]
    fn metrics_show_value_unit_and_detail() {
        let mut state = State::new();
        state.readings[Metric::CpuLoad] = Reading::Value(12.4);
        state.readings[Metric::Ram] = Reading::Used {
            used: 8. * GIB,
            total: 16. * GIB,
        };
        assert_eq!(render(&state, "{cpu.load}"), "12 %");
        assert_eq!(render(&state, "{cpu.load:value}"), "12");
        assert_eq!(render(&state, "{cpu.load:unit}"), "%");
        assert_eq!(render(&state, "CPU: { cpu.load : value }!"), "CPU: 12!");
        assert_eq!(render(&state, "{memory.ram}"), "8,0 / 16,0 GB");
        assert_eq!(render(&state, "{memory.ram:detail}"), "50 %");
    }

    #[test]
    fn missing_data_is_shown_only_where_the_value_goes() {
        let state = State::new();
        assert_eq!(render(&state, "{cpu.load}"), "N/D");
        assert_eq!(render(&state, "{cpu.load:value}"), "N/D");
        assert_eq!(render(&state, "{cpu.load:unit}"), "");
        assert_eq!(render(&state, "{cpu.load:detail}"), "");
        assert_eq!(render(&state, "{system.top_cpu:left1}"), "N/D");
        assert_eq!(render(&state, "{system.top_cpu:left2}"), "");
        assert_eq!(render(&state, "{system.top_cpu:right1}"), "");
    }

    #[test]
    fn hardware_names_are_shown_when_known() {
        let mut state = State::new();
        state.names = vec![
            (Section::Cpu, "Intel Core i3-10100".into()),
            (Section::Igpu, String::new()),
        ];
        assert_eq!(render(&state, "{cpu.name}"), "Intel Core i3-10100");
        assert_eq!(render(&state, "{cpu.name:unit}{cpu.name:detail}"), "");
        assert_eq!(render(&state, "{dgpu.name} {igpu.name}"), "N/D N/D");
    }

    #[test]
    fn time_is_written_in_spanish() {
        for (text, expected) in [
            (
                "{time.weekday:title} {time.day} de {time.month}",
                "Martes 15 de diciembre",
            ),
            ("{time.hour}:{time.minute}:{time.second}", "14:05:09"),
            ("{time.hour12} {time.ampm}", "2 PM"),
            ("{time.month_short:upper}", "DIC"),
            ("{time.month_number}/{time.year}", "12/2026"),
            ("{time.day:unit}{time.day:detail}", ""),
        ] {
            assert_eq!(render_at(CLOCK, text), expected);
        }
        let midnight = Clock { hour: 0, ..CLOCK };
        assert_eq!(render_at(midnight, "{time.hour12} {time.ampm}"), "12 AM");
        let noon = Clock { hour: 12, ..CLOCK };
        assert_eq!(render_at(noon, "{time.hour12} {time.ampm}"), "12 PM");
    }

    #[test]
    fn short_names_and_capitals_respect_accents() {
        let short = "{time.weekday_short} {time.month_short}";
        let wednesday = Clock {
            weekday: 3,
            month: 1,
            ..CLOCK
        };
        assert_eq!(render_at(wednesday, short), "mié ene");
        let saturday = Clock {
            weekday: 6,
            month: 9,
            ..CLOCK
        };
        assert_eq!(render_at(saturday, short), "sáb sep");
        assert_eq!(render_at(saturday, "{time.weekday:upper}"), "SÁBADO");
        let title = Format::Title.apply(("ñandú".into(), String::new(), String::new()));
        assert_eq!(title, "Ñandú");
        assert_eq!(
            render_at(saturday, "{time.hour12:pad}:{time.minute}"),
            "02:05"
        );
        let pad = |value: &str| Format::Pad.apply((value.into(), "%".into(), String::new()));
        assert_eq!(
            (pad("7"), pad("12"), pad("N/D"), pad("")),
            ("07".into(), "12".into(), "N/D".into(), String::new())
        );
    }

    #[test]
    fn weekday_and_year_day_come_as_numbers_too() {
        assert_eq!(
            render_at(CLOCK, "{time.weekday_number} {time.yday}/{time.year_days}"),
            "2 349/365"
        );
        let sunday = Clock {
            weekday: 0,
            ..CLOCK
        };
        assert_eq!(number("time.weekday_number", sunday), Some(7.));
        let leap = Clock {
            year: 2028,
            month: 3,
            day: 1,
            ..CLOCK
        };
        assert_eq!(number("time.yday", leap), Some(61.));
        assert_eq!(number("time.year_days", leap), Some(366.));
        let century = Clock {
            year: 2100,
            month: 3,
            day: 1,
            ..CLOCK
        };
        assert_eq!(render_at(century, "{time.yday}/{time.year_days}"), "60/365");
    }

    #[test]
    fn seconds_count_from_the_year_one() {
        let at = |year, month, day, hour, minute, second| {
            let clock = Clock {
                year,
                month,
                day,
                hour,
                minute,
                second,
                ..CLOCK
            };
            clock.seconds()
        };
        // The same values as Python's `date.toordinal`.
        assert_eq!(at(1, 1, 1, 0, 0, 0), 0);
        assert_eq!(at(2000, 3, 1, 12, 30, 15), 63_087_510_615);
        assert_eq!(CLOCK.seconds(), 63_932_940_309);
        assert_eq!(at(2024, 12, 31, 23, 59, 59) + 1, at(2025, 1, 1, 0, 0, 0));
    }

    #[test]
    fn cells_come_from_lines_split_at_the_first_tab() {
        let mut state = State::new();
        state.readings[Metric::TopCpu] = Reading::Text("chrome\t12 %\ncode\t3 %".into());
        assert_eq!(
            render(&state, "{system.top_cpu:left2}={system.top_cpu:right2}"),
            "code=3 %"
        );
        assert_eq!(render(&state, "{system.top_cpu:left3}"), "");
        assert_eq!(render(&state, "{system.top_cpu:right3}"), "");
        state.readings[Metric::TopCpu] = Reading::Text("a\tb\tc".into());
        assert_eq!(render(&state, "{system.top_cpu:right1}"), "b\tc");
    }

    #[test]
    fn doubled_braces_are_literal() {
        let mut state = State::new();
        state.readings[Metric::CpuLoad] = Reading::Value(12.4);
        assert_eq!(render(&state, "{{{cpu.load}}}"), "{12 %}");
        assert_eq!(render(&state, "{{cpu.load}}"), "{cpu.load}");
        assert_eq!(render(&state, ""), "");
    }

    #[test]
    fn calculations_are_written_with_their_decimals() {
        let mut state = State::new();
        state.readings[Metric::NetDown] = Reading::Value(1024. * 1024.);
        state.readings[Metric::NetUp] = Reading::Value(512. * 1024.);
        for (text, expected) in [
            ("{= (net.down + net.up) / 1048576 :1}", "1,5"),
            ("{=net.down/1048576:0} MB/s", "1 MB/s"),
            ("{ = 2 / 3 : 6 }", "0,666667"),
            ("{= 2 / 3}", "1"),
            ("{= 1234567.5 :2}", "1234567,50"),
            ("{= 1 / 0}", "N/D"),
            ("{= cpu.load + 1 :2}", "N/D"),
            ("{= -0.2}", "0"),
            ("{= -0.04 :1}", "0,0"),
            ("{= -0.06 :1}", "-0,1"),
            ("{= -10}", "-10"),
            ("{{= 1}}", "{= 1}"),
        ] {
            assert_eq!(render(&state, text), expected, "{text}");
        }
    }

    #[test]
    fn wrong_calculations_are_errors() {
        for (text, expected) in [
            (
                "{= 1 :9}",
                "formato desconocido `9` en `= 1 :9`: un cálculo lleva de 0 a 6 decimales",
            ),
            (
                "{= 1 :}",
                "formato desconocido `` en `= 1 :`: un cálculo lleva de 0 a 6 decimales",
            ),
            (
                "{= 1 :10 }",
                "formato desconocido `10` en `= 1 :10`: un cálculo lleva de 0 a 6 decimales",
            ),
            ("{=}", "cálculo inválido: falta un valor"),
            ("{= 1 :2 :3}", "cálculo inválido: no se esperaba `:`"),
            ("{= foo}", "dato desconocido `foo`"),
            ("{= 1", "falta cerrar una llave"),
        ] {
            assert_eq!(Template::parse(text), Err(expected.into()), "{text}");
        }
    }

    #[test]
    fn errors_explain_what_is_wrong() {
        for (text, expected) in [
            ("{cpu.lod}", "dato desconocido `cpu.lod`"),
            ("{time.name}", "dato desconocido `time.name`"),
            ("{memory.name}", "dato desconocido `memory.name`"),
            ("{}", "dato desconocido ``"),
            ("{cpu.load:x}", "formato desconocido `x` en `cpu.load:x`"),
            (
                "{cpu.load:left0}",
                "formato desconocido `left0` en `cpu.load:left0`",
            ),
            (
                "{cpu.load:right10}",
                "formato desconocido `right10` en `cpu.load:right10`",
            ),
            ("{cpu.load", "falta cerrar una llave"),
            ("{cpu.load {cpu.temp}", "falta cerrar una llave"),
            ("a } b", "llave de cierre sin abrir"),
        ] {
            assert_eq!(Template::parse(text), Err(expected.into()), "{text}");
        }
    }

    #[test]
    fn keys_lists_the_data_in_order() {
        let template = Template::parse("{cpu.load} a las {time.hour:value}").unwrap();
        assert_eq!(
            template.keys().collect::<Vec<_>>(),
            [Key::Metric(Metric::CpuLoad), Key::Time(Time::Hour)]
        );
        let template = Template::parse("{= net.down + net.up :1} {cpu.load}").unwrap();
        assert_eq!(
            template.keys().collect::<Vec<_>>(),
            [Metric::NetDown, Metric::NetUp, Metric::CpuLoad].map(Key::Metric)
        );
    }

    #[test]
    fn every_metric_key_is_recognised() {
        for &m in Metric::ALL {
            assert_eq!(Key::parse(m.key()), Some(Key::Metric(m)));
        }
    }

    #[test]
    fn only_some_data_has_a_natural_scale() {
        let range = |key| Key::parse(key).unwrap().range();
        assert_eq!(range("cpu.load"), Some((0., 100.)));
        assert_eq!(range("memory.ram"), Some((0., 100.)));
        assert_eq!(range("cpu.temp"), Some((0., 100.)));
        assert_eq!(range("time.hour"), Some((0., 24.)));
        assert_eq!(range("time.hour12"), Some((0., 12.)));
        assert_eq!(range("time.minute"), Some((0., 60.)));
        assert_eq!(range("net.down"), None);
        assert_eq!(range("time.day"), None);
        assert_eq!(range("cpu.name"), None);
    }

    #[test]
    fn numbers_carry_the_fraction_and_texts_have_none() {
        assert!(close(number("time.hour", CLOCK), 14. + 5. / 60.));
        assert!(close(number("time.hour12", CLOCK), 2. + 5. / 60.));
        assert!(close(number("time.minute", CLOCK), 5. + 9. / 60.));
        assert_eq!(number("time.second", CLOCK), Some(9.));
        assert_eq!(number("time.year", CLOCK), Some(2026.));
        for key in [
            "time.weekday",
            "time.month",
            "time.ampm",
            "cpu.name",
            "cpu.load",
        ] {
            assert_eq!(number(key, CLOCK), None, "{key}");
        }
        let mut state = State::new();
        state.readings[Metric::CpuLoad] = Reading::Value(12.4);
        let load = with_data(&state, CLOCK, |data| {
            Key::Metric(Metric::CpuLoad).number(data)
        });
        assert_eq!(load, Some(12.4));
    }

    #[test]
    fn battery_data_formats_laptop_and_desktop_states() {
        let eval = |power: Power, text: &str| {
            let template = Template::parse(text).unwrap();
            template.render(&Data {
                state: &State::new(),
                settings: &Settings::default(),
                live: &Live::default(),
                clock: CLOCK,
                power,
                now: Instant::now(),
            })
        };
        let laptop = Power {
            present: true,
            percent: Some(74),
            charging: false,
            plugged: false,
            remaining_secs: Some(3 * 3600 + 25 * 60),
        };
        assert_eq!(
            eval(
                laptop,
                "{battery.percent} · {battery.status} · {battery.remaining}"
            ),
            "74 % · En batería · 3 h 25 min"
        );
        let desktop = Power {
            present: false,
            percent: None,
            charging: false,
            plugged: true,
            remaining_secs: None,
        };
        assert_eq!(
            eval(
                desktop,
                "{battery.present}|{battery.status}|{battery.remaining}"
            ),
            "0|Corriente alterna|Conectada"
        );
    }
}
