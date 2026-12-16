//! The weather of a city, from open-meteo.com. It is the only part of the app
//! that uses the internet, and only once the user has written a city.
use super::Outlet;
use crate::widgets::value::WEEKDAYS;
use std::path::Path;

/// Today and the following ones.
pub const DAYS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Day {
    /// Celsius.
    pub max: f64,
    pub min: f64,
    /// Chance of rain, percent.
    pub rain: f64,
    /// WMO code of the sky.
    pub code: u16,
    /// From Sunday.
    pub weekday: u16,
}

/// Temperatures in Celsius and wind in km/h.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// As the service writes it.
    pub city: String,
    pub temp: f64,
    pub feels: f64,
    pub humidity: f64,
    pub wind: f64,
    pub code: u16,
    /// The sun is up.
    pub day: bool,
    pub days: [Day; DAYS],
    /// When it was received, such as "14:30", or "lun 14:30" if it is not from
    /// today.
    pub time: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weather {
    /// The last one known, even if it is old.
    pub report: Option<Report>,
    /// Why there is nothing newer. Empty if everything is fine.
    pub problem: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    City,
    Temp,
    Feels,
    Humidity,
    Wind,
    /// The sky in words.
    Text,
    Code,
    /// 1 during the day and 0 at night.
    Day,
    Time,
    Problem,
    /// Counted from today, which is 0.
    Max(usize),
    Min(usize),
    Rain(usize),
    DayText(usize),
    DayCode(usize),
    DayName(usize),
}

impl Key {
    pub fn parse(name: &str) -> Option<Self> {
        // "day1_max" is the one of tomorrow.
        let (day, part) = match name.strip_prefix("day").and_then(|n| n.split_once('_')) {
            Some((day, part)) => {
                let day = day.parse().ok().filter(|day| (1..DAYS).contains(day))?;
                (day, part)
            }
            None => (0, name),
        };
        Some(match (part, day) {
            ("max", day) => Self::Max(day),
            ("min", day) => Self::Min(day),
            ("rain", day) => Self::Rain(day),
            ("text", 1..) => Self::DayText(day),
            ("code", 1..) => Self::DayCode(day),
            ("name", 1..) => Self::DayName(day),
            ("city", 0) => Self::City,
            ("temp", 0) => Self::Temp,
            ("feels", 0) => Self::Feels,
            ("humidity", 0) => Self::Humidity,
            ("wind", 0) => Self::Wind,
            ("text", 0) => Self::Text,
            ("code", 0) => Self::Code,
            ("day", 0) => Self::Day,
            ("time", 0) => Self::Time,
            ("problem", 0) => Self::Problem,
            _ => return None,
        })
    }

    pub fn numeric(self) -> bool {
        use Key::*;
        !matches!(self, City | Text | Time | Problem | DayText(_) | DayName(_))
    }

    pub fn number(self, weather: &Weather) -> Option<f64> {
        let report = weather.report.as_ref()?;
        Some(match self {
            Self::Temp => report.temp,
            Self::Feels => report.feels,
            Self::Humidity => report.humidity,
            Self::Wind => report.wind,
            Self::Code => report.code.into(),
            Self::Day => report.day.into(),
            Self::Max(day) => report.days[day].max,
            Self::Min(day) => report.days[day].min,
            Self::Rain(day) => report.days[day].rain,
            Self::DayCode(day) => report.days[day].code.into(),
            Self::City
            | Self::Text
            | Self::Time
            | Self::Problem
            | Self::DayText(_)
            | Self::DayName(_) => return None,
        })
    }

    pub fn range(self) -> Option<(f64, f64)> {
        match self {
            Self::Humidity | Self::Rain(_) => Some((0., 100.)),
            Self::Day => Some((0., 1.)),
            _ => None,
        }
    }

    pub fn text(self, weather: &Weather, fahrenheit: bool) -> Option<(String, String)> {
        let plain = |text: &str| Some((text.to_owned(), String::new()));
        if self == Self::Problem {
            return plain(&weather.problem);
        }
        let report = weather.report.as_ref()?;
        let with = |value: f64, unit: &str| {
            // Adding zero takes the sign away from a negative zero.
            Some((format!("{:.0}", value.round() + 0.), unit.to_owned()))
        };
        match self {
            Self::City => plain(&report.city),
            Self::Time => plain(&report.time),
            Self::Text => plain(sky(report.code)),
            Self::DayText(day) => plain(sky(report.days[day].code)),
            Self::DayName(day) => plain(WEEKDAYS[usize::from(report.days[day].weekday) % 7]),
            Self::Temp | Self::Feels | Self::Max(_) | Self::Min(_) => {
                let celsius = self.number(weather)?;
                if fahrenheit {
                    with(celsius * 1.8 + 32., "°F")
                } else {
                    with(celsius, "°C")
                }
            }
            Self::Humidity | Self::Rain(_) => with(self.number(weather)?, "%"),
            Self::Wind => with(report.wind, "km/h"),
            _ => with(self.number(weather)?, ""),
        }
    }
}

/// What each WMO code means.
fn sky(code: u16) -> &'static str {
    match code {
        0 => "despejado",
        1 => "casi despejado",
        2 => "algo nublado",
        3 => "nublado",
        45 | 48 => "niebla",
        51 | 53 | 55 => "llovizna",
        56 | 57 => "llovizna helada",
        61 => "lluvia débil",
        63 => "lluvia",
        65 => "lluvia fuerte",
        66 | 67 => "lluvia helada",
        71 => "nevada débil",
        73 | 77 => "nieve",
        75 => "nevada fuerte",
        80 | 81 => "chaparrones",
        82 => "chaparrones fuertes",
        85 | 86 => "chaparrones de nieve",
        95 => "tormenta",
        96 | 99 => "tormenta con granizo",
        _ => "sin datos del cielo",
    }
}

pub fn run(_outlet: &Outlet<Weather>, _city: &str, _cache: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_carry_the_unit_of_the_user() {
        let day = |weekday| Day {
            max: 30.4,
            min: -0.3,
            rain: 80.,
            code: 95,
            weekday,
        };
        let weather = Weather {
            report: Some(Report {
                city: "Salta".into(),
                temp: 20.,
                feels: 19.6,
                humidity: 40.,
                wind: 7.5,
                code: 0,
                day: true,
                days: [day(6), day(0), day(1), day(2)],
                time: "10:00".into(),
            }),
            problem: String::new(),
        };
        let text = |name, fahrenheit| {
            let (value, unit) = Key::parse(name).unwrap().text(&weather, fahrenheit)?;
            Some(format!("{value}{unit}"))
        };
        for (name, expected) in [
            ("temp", "20°C"),
            ("feels", "20°C"),
            ("min", "0°C"),
            ("wind", "8km/h"),
            ("text", "despejado"),
            ("day1_name", "domingo"),
            ("day3_text", "tormenta"),
            ("day2_rain", "80%"),
            ("problem", ""),
        ] {
            assert_eq!(text(name, false).unwrap(), expected, "{name}");
        }
        assert_eq!(text("temp", true).unwrap(), "68°F");
        for name in ["day0_max", "day4_max", "day1_temp", "dayx_max", "name"] {
            assert_eq!(Key::parse(name), None, "{name}");
        }
        assert_eq!(Key::Temp.text(&Weather::default(), false), None);
    }
}
