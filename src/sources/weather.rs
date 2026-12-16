//! The weather of a city, from open-meteo.com. It only uses the internet once
//! the user has written a city.
use super::{
    Outlet,
    web::{self, Failure},
};
use crate::widgets::value::{Clock, WEEKDAYS};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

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
    /// 1 or 0: there is a report, even if it is old.
    Known,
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
            ("known", 0) => Self::Known,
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
        if self == Self::Known {
            return Some(weather.report.is_some().into());
        }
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
            | Self::Known
            | Self::DayText(_)
            | Self::DayName(_) => return None,
        })
    }

    pub fn range(self) -> Option<(f64, f64)> {
        match self {
            Self::Humidity | Self::Rain(_) => Some((0., 100.)),
            Self::Known | Self::Day => Some((0., 1.)),
            _ => None,
        }
    }

    pub fn text(self, weather: &Weather, fahrenheit: bool) -> Option<(String, String)> {
        let plain = |text: &str| Some((text.to_owned(), String::new()));
        if self == Self::Problem {
            return plain(&weather.problem);
        }
        if self == Self::Known {
            return plain(if weather.report.is_some() { "1" } else { "0" });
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

const SEARCH: &str = "geocoding-api.open-meteo.com";
const FORECAST: &str = "api.open-meteo.com";
/// Bytes. No answer that is useful here comes close.
const LARGEST: usize = 256 * 1024;
/// Seconds between two questions, which is how often it changes there.
const EVERY: u64 = 30 * 60;
/// Seconds before trying again after each failure in a row.
const PAUSES: [u64; 5] = [30, 60, 120, 300, 900];
/// The time is looked at this often instead of waiting for all of it, so that
/// after a suspension the weather is not old.
const LOOK: Duration = Duration::from_secs(20);

const UNEXPECTED: &str = "open-meteo.com respondió algo inesperado.";

#[derive(Clone, Debug, PartialEq)]
struct Place {
    name: String,
    latitude: f64,
    longitude: f64,
}

/// The last answers, as they are kept in the file.
#[derive(Clone, Debug, Default, PartialEq)]
struct Saved {
    place: Option<Place>,
    forecast: Value,
    /// When the forecast came: seconds since 1970, and the date and time here.
    at: u64,
    clock: [u16; 6],
}

pub fn run(outlet: &Outlet<Weather>, city: &str, cache: &Path) {
    let mut saved = Saved::load(cache, city).unwrap_or_default();
    let mut due = saved.at + EVERY;
    let (mut failures, mut problem) = (0, String::new());
    loop {
        // Also if the clock of the computer went back.
        let now = seconds();
        if now >= due || due > now + EVERY {
            match ask(city, &mut saved) {
                Ok(()) => {
                    (saved.at, saved.clock) = (now, moment());
                    (failures, problem) = (0, String::new());
                    due = now + EVERY;
                    // Another city may have been chosen meanwhile, and its
                    // answer must not be lost.
                    if !outlet.wait(Duration::ZERO) {
                        return;
                    }
                    let _ = fs::write(cache, saved.json(city).to_string());
                }
                Err(why) => {
                    problem = why;
                    due = now + PAUSES[failures.min(PAUSES.len() - 1)];
                    failures += 1;
                }
            }
        }
        outlet.publish(Weather {
            report: saved.report(moment()),
            problem: problem.clone(),
        });
        if !outlet.wait(LOOK) {
            return;
        }
    }
}

fn seconds() -> u64 {
    let unix = SystemTime::now().duration_since(UNIX_EPOCH);
    unix.unwrap_or_default().as_secs()
}

/// Year, month, day, weekday, hour and minute.
fn moment() -> [u16; 6] {
    let now = Clock::now();
    [
        now.year,
        now.month,
        now.day,
        now.weekday,
        now.hour,
        now.minute,
    ]
}

fn ask(city: &str, saved: &mut Saved) -> Result<(), String> {
    let get = |host, path: String| {
        let data = web::get(host, &path, LARGEST).map_err(|failure| match failure {
            Failure::Unreachable => "Sin conexión con open-meteo.com.".to_owned(),
            Failure::Status(code) => format!("open-meteo.com respondió con el error {code}."),
            Failure::TooBig => UNEXPECTED.to_owned(),
        })?;
        serde_json::from_slice::<Value>(&data).map_err(|_| UNEXPECTED.to_owned())
    };
    let place = match &saved.place {
        Some(place) => place,
        None => {
            let found = get(SEARCH, search(city))?;
            let found = find(&found, city).ok_or_else(|| format!("No se encontró «{city}»."))?;
            saved.place.insert(found)
        }
    };
    let forecast = get(FORECAST, question(place))?;
    if report(&forecast, "", "").is_none() {
        return Err(UNEXPECTED.into());
    }
    saved.forecast = forecast;
    Ok(())
}

/// What goes before and after the comma in "Córdoba, Argentina".
fn parts(city: &str) -> (&str, &str) {
    let (name, region) = city.split_once(',').unwrap_or((city, ""));
    (name.trim(), region.trim())
}

/// The service only looks for the name.
fn search(city: &str) -> String {
    let name = web::escape(parts(city).0);
    format!("/v1/search?name={name}&count=20&language=es&format=json")
}

/// The first result, which is the most populated, of the region if there is one.
fn find(answer: &Value, city: &str) -> Option<Place> {
    let region = plain(parts(city).1);
    let matches = |result: &&Value| {
        let names = ["country", "country_code", "admin1", "admin2"];
        let mut names = names.iter().filter_map(|key| result[key].as_str());
        region.is_empty() || names.any(|name| plain(name).contains(&region))
    };
    let result = answer["results"].as_array()?.iter().find(matches)?;
    Some(Place {
        name: result["name"].as_str()?.into(),
        latitude: result["latitude"].as_f64()?,
        longitude: result["longitude"].as_f64()?,
    })
}

/// Lower case and without accents, to compare.
fn plain(text: &str) -> String {
    let letter = |c| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    };
    text.to_lowercase().chars().map(letter).collect()
}

fn question(place: &Place) -> String {
    let (latitude, longitude) = (place.latitude, place.longitude);
    format!(
        "/v1/forecast?latitude={latitude}&longitude={longitude}\
         &current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,\
         weather_code,wind_speed_10m\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,\
         precipitation_probability_max\
         &timezone=auto&forecast_days={DAYS}"
    )
}

fn report(forecast: &Value, city: &str, time: &str) -> Option<Report> {
    let (now, daily) = (&forecast["current"], &forecast["daily"]);
    let code = |value: &Value| value.as_u64().and_then(|code| code.try_into().ok());
    let mut days = [Day::default(); DAYS];
    for (i, day) in days.iter_mut().enumerate() {
        *day = Day {
            max: daily["temperature_2m_max"][i].as_f64()?,
            min: daily["temperature_2m_min"][i].as_f64()?,
            // Some places do not have it.
            rain: daily["precipitation_probability_max"][i]
                .as_f64()
                .unwrap_or_default(),
            code: code(&daily["weather_code"][i])?,
            weekday: weekday(daily["time"][i].as_str()?)?,
        };
    }
    Some(Report {
        city: city.into(),
        temp: now["temperature_2m"].as_f64()?,
        feels: now["apparent_temperature"].as_f64()?,
        humidity: now["relative_humidity_2m"].as_f64()?,
        wind: now["wind_speed_10m"].as_f64()?,
        code: code(&now["weather_code"])?,
        day: now["is_day"] == 1,
        days,
        time: time.into(),
    })
}

/// Of a date such as "2026-12-16", from Sunday.
fn weekday(date: &str) -> Option<u16> {
    let mut parts = date.splitn(3, '-').map(|part| part.parse::<u16>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // January and February count as part of the previous year, which leaves the
    // leap day at the end of it.
    const SHIFT: [u16; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let year = year - u16::from(month < 3);
    Some((year + year / 4 - year / 100 + year / 400 + SHIFT[usize::from(month) - 1] + day) % 7)
}

/// "14:30", with the day before it if it was not today.
fn label(then: [u16; 6], now: [u16; 6]) -> String {
    let [.., weekday, hour, minute] = then;
    let time = format!("{hour:02}:{minute:02}");
    if then[..3] == now[..3] {
        return time;
    }
    let day: String = WEEKDAYS[usize::from(weekday) % 7].chars().take(3).collect();
    format!("{day} {time}")
}

impl Saved {
    fn report(&self, now: [u16; 6]) -> Option<Report> {
        let name = &self.place.as_ref()?.name;
        report(&self.forecast, name, &label(self.clock, now))
    }

    /// `None` if there is nothing for this city.
    fn load(file: &Path, city: &str) -> Option<Self> {
        let saved: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        if saved["city"] != city {
            return None;
        }
        Some(Self {
            place: Some(Place {
                name: saved["name"].as_str()?.into(),
                latitude: saved["latitude"].as_f64()?,
                longitude: saved["longitude"].as_f64()?,
            }),
            forecast: saved["forecast"].clone(),
            // One far away would overflow later.
            at: saved["at"].as_u64()?.min(u64::MAX / 2),
            clock: serde_json::from_value(saved["clock"].clone()).ok()?,
        })
    }

    fn json(&self, city: &str) -> Value {
        let place = self.place.as_ref();
        json!({
            "city": city,
            "name": place.map(|p| &p.name),
            "latitude": place.map(|p| p.latitude),
            "longitude": place.map(|p| p.longitude),
            "forecast": self.forecast,
            "at": self.at,
            "clock": self.clock,
        })
    }
}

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
        assert_eq!(Key::Known.number(&weather), Some(1.));
        assert_eq!(Key::Known.number(&Weather::default()), Some(0.));
    }

    /// As the service sends it, without what is not used.
    fn answer() -> Value {
        json!({
            "current": {
                "time": "2026-12-16T06:15", "temperature_2m": -0.2, "relative_humidity_2m": 95,
                "apparent_temperature": -3.1, "is_day": 0, "weather_code": 1, "wind_speed_10m": 4.7
            },
            "daily": {
                "time": ["2026-12-16", "2026-12-17", "2026-12-18", "2026-12-19"],
                "weather_code": [61, 63, 61, 61],
                "temperature_2m_max": [10.8, 11.7, 10.8, 12.8],
                "temperature_2m_min": [-0.9, 5.3, 5.5, 6.1],
                "precipitation_probability_max": [90, 93, null, 90]
            }
        })
    }

    #[test]
    fn answers_are_understood() {
        let found = report(&answer(), "Madrid", "10:00").unwrap();
        assert_eq!((found.temp, found.feels, found.wind), (-0.2, -3.1, 4.7));
        assert!(!found.day);
        let second = Day {
            max: 11.7,
            min: 5.3,
            rain: 93.,
            code: 63,
            weekday: 4,
        };
        assert_eq!(found.days[1], second);
        assert_eq!(found.days[2].rain, 0.);

        let mut short = answer();
        short["daily"]["time"].as_array_mut().unwrap().pop();
        for wrong in [json!(null), json!({"error": true}), json!([1]), short] {
            assert_eq!(report(&wrong, "", ""), None, "{wrong}");
        }
    }

    #[test]
    fn the_region_chooses_between_cities_with_the_same_name() {
        let city = |country: &str, admin: &str, latitude: f64| {
            json!({
                "name": "Córdoba", "country": country, "admin1": admin,
                "latitude": latitude, "longitude": 1
            })
        };
        let answer = json!({"results": [
            city("Argentina", "Provincia de Córdoba", 1.),
            city("España", "Andalucía", 2.),
            city("México", "Veracruz", 3.),
        ]});
        let latitude = |city| find(&answer, city).map(|place| place.latitude);
        assert_eq!(latitude("cordoba"), Some(1.));
        assert_eq!(latitude("Córdoba, España"), Some(2.));
        assert_eq!(latitude("Córdoba , mexico "), Some(3.));
        assert_eq!(latitude("Córdoba, Andalucia"), Some(2.));
        assert_eq!(latitude("Córdoba, Chile"), None);
        assert_eq!(find(&json!({"generationtime_ms": 0.1}), "x"), None);
        // The region is not sent.
        assert!(search("Río Cuarto, Argentina").starts_with("/v1/search?name=R%C3%ADo%20Cuarto&"));
    }

    #[test]
    fn weekdays_come_from_the_date() {
        for (date, expected) in [
            ("2026-12-16", 3),
            ("2028-02-29", 2),
            ("2028-03-01", 3),
            ("2027-01-01", 5),
            ("2000-01-01", 6),
        ] {
            assert_eq!(weekday(date), Some(expected), "{date}");
        }
        for wrong in [
            "",
            "2026-12",
            "2026-13-01",
            "2026-00-01",
            "0-01-01",
            "60000-01-01",
            "a-b-c",
        ] {
            assert_eq!(weekday(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_last_answer_is_kept_with_its_time() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("weather.json");
        let place = Place {
            name: "Madrid".into(),
            latitude: 40.4,
            longitude: -3.7,
        };
        let saved = Saved {
            place: Some(place),
            forecast: answer(),
            at: 1000,
            clock: [2026, 12, 15, 2, 9, 5],
        };
        fs::write(&file, saved.json("madrid").to_string()).unwrap();
        assert_eq!(Saved::load(&file, "madrid"), Some(saved.clone()));
        assert_eq!(Saved::load(&file, "Salta"), None);
        let time = |now| saved.report(now).unwrap().time;
        assert_eq!(time([2026, 12, 15, 2, 23, 0]), "09:05");
        assert_eq!(time([2026, 12, 16, 3, 1, 0]), "mar 09:05");
        fs::write(&file, "{").unwrap();
        assert_eq!(Saved::load(&file, "madrid"), None);
        assert_eq!(Saved::default().report([0; 6]), None);
    }

    /// Run it by hand: `cargo test real_weather -- --ignored`.
    #[test]
    #[ignore = "uses the internet"]
    fn real_weather() {
        let mut saved = Saved::default();
        ask("Madrid, España", &mut saved).unwrap();
        println!("{:#?}", saved.report(moment()).unwrap());
        assert!(ask("xqzzk", &mut Saved::default()).is_err());
        assert_eq!(
            web::get(FORECAST, "/v1/forecast", LARGEST),
            Err(Failure::Status(400))
        );
        assert_eq!(
            web::get("no.invalid", "/", LARGEST),
            Err(Failure::Unreachable)
        );
        assert_eq!(
            web::get("expired.badssl.com", "/", LARGEST),
            Err(Failure::Unreachable)
        );
    }
}
