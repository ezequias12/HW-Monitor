//! Data that only some widgets use: music, sound, weather and the recycle bin. Each source has
//! its own thread, which exists only while an open widget asks for it.
pub mod audio;
pub mod music;
pub mod recycle;
pub mod spectrum;
pub mod weather;
pub mod web;

use crate::desktop;
use music::Music;
use recycle::Recycle;
use spectrum::Spectrum;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};
use weather::Weather;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Music,
    Audio,
    Weather,
    Recycle,
}

/// The sources that are needed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub music: bool,
    pub audio: bool,
    pub weather: bool,
    pub recycle: bool,
}

impl Wanted {
    pub fn add(&mut self, source: Source) {
        *match source {
            Source::Music => &mut self.music,
            Source::Audio => &mut self.audio,
            Source::Weather => &mut self.weather,
            Source::Recycle => &mut self.recycle,
        } = true;
    }

    pub fn has(self, source: Source) -> bool {
        match source {
            Source::Music => self.music,
            Source::Audio => self.audio,
            Source::Weather => self.weather,
            Source::Recycle => self.recycle,
        }
    }

    pub fn or(self, other: Self) -> Self {
        Self {
            music: self.music || other.music,
            audio: self.audio || other.audio,
            weather: self.weather || other.weather,
            recycle: self.recycle || other.recycle,
        }
    }
}

/// Latest data of every source. The ones that are not running have their
/// defaults.
#[derive(Clone, Debug, Default)]
pub struct Live {
    pub music: Music,
    pub spectrum: Spectrum,
    pub weather: Weather,
    pub recycle: Recycle,
}

/// What the thread of a source uses to talk to the app. Once the source is not
/// needed `wait` returns false and whatever it publishes goes nowhere.
pub struct Outlet<T> {
    data: Arc<Mutex<T>>,
    stop: Receiver<()>,
    /// The app has not looked at the last change yet.
    pending: Arc<AtomicBool>,
    source: Source,
}

impl<T: PartialEq> Outlet<T> {
    /// Waits for this long, or less if it has to end. False means to end.
    pub fn wait(&self, time: Duration) -> bool {
        self.stop.recv_timeout(time) == Err(RecvTimeoutError::Timeout)
    }

    /// Stores new data and tells the app, unless it is the same.
    pub fn publish(&self, data: T) {
        let mut current = lock(&self.data);
        if *current == data {
            return;
        }
        *current = data;
        drop(current);
        // One notice at a time: a slow drawing must not pile them up.
        if !self.pending.swap(true, Ordering::AcqRel) {
            desktop::live(self.source);
        }
    }
}

/// A source at work. Dropping it ends its thread, without waiting for it.
struct Running<T> {
    data: Arc<Mutex<T>>,
    pending: Arc<AtomicBool>,
    _stop: Sender<()>,
}

impl<T: Clone + Default + Send + 'static> Running<T> {
    fn start(source: Source, run: impl FnOnce(Outlet<T>) + Send + 'static) -> Self {
        let data = Arc::new(Mutex::new(T::default()));
        let pending = Arc::new(AtomicBool::new(false));
        let (_stop, stop) = mpsc::channel();
        let outlet = Outlet {
            data: data.clone(),
            stop,
            pending: pending.clone(),
            source,
        };
        thread::spawn(move || run(outlet));
        Self {
            data,
            pending,
            _stop,
        }
    }

    fn read(&self) -> T {
        self.pending.store(false, Ordering::Release);
        lock(&self.data).clone()
    }
}

fn lock<T>(data: &Mutex<T>) -> MutexGuard<'_, T> {
    data.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Sources {
    /// Where the last weather is kept.
    cache: PathBuf,
    music: Option<Running<Music>>,
    audio: Option<Running<Spectrum>>,
    /// With the city it was started for.
    weather: Option<(String, Running<Weather>)>,
    recycle: Option<Running<Recycle>>,
}

impl Sources {
    pub fn new(cache: PathBuf) -> Self {
        Self {
            cache,
            music: None,
            audio: None,
            weather: None,
            recycle: None,
        }
    }

    /// Starts and stops whatever is necessary. Without a city there is no
    /// weather, which is the only source that uses the network.
    pub fn want(&mut self, wanted: Wanted, city: &str) {
        if wanted.music != self.music.is_some() {
            self.music = wanted
                .music
                .then(|| Running::start(Source::Music, music::run));
        }
        if wanted.audio != self.audio.is_some() {
            self.audio = wanted
                .audio
                .then(|| Running::start(Source::Audio, audio::run));
        }
        if wanted.recycle != self.recycle.is_some() {
            self.recycle = wanted
                .recycle
                .then(|| Running::start(Source::Recycle, recycle::run));
        }
        let city = Some(city.trim()).filter(|city| wanted.weather && !city.is_empty());
        if self.weather.as_ref().map(|(city, _)| city.as_str()) != city {
            self.weather = city.map(|city| {
                let (name, cache) = (city.to_owned(), self.cache.clone());
                let run = move |outlet| weather::run(&outlet, &name, &cache);
                (city.to_owned(), Running::start(Source::Weather, run))
            });
        }
    }

    pub fn read(&self) -> Live {
        Live {
            music: self.music.as_ref().map(Running::read).unwrap_or_default(),
            spectrum: self.audio.as_ref().map(Running::read).unwrap_or_default(),
            weather: match &self.weather {
                Some((_, running)) => running.read(),
                None => Weather {
                    report: None,
                    problem: "Falta elegir la ciudad en Configuración.".into(),
                },
            },
            recycle: self.recycle.as_ref().map(Running::read).unwrap_or_default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Music(music::Key),
    /// Loudness from 0 to 100.
    Level,
    /// Volume of the device from 0 to 100, and whether it is muted.
    Volume,
    Muted,
    Weather(weather::Key),
    Recycle(recycle::Key),
}

impl Key {
    /// "music.title", "audio.level", "weather.temp"...
    pub fn parse(name: &str) -> Option<Self> {
        match name.split_once('.')? {
            ("music", name) => music::Key::parse(name).map(Self::Music),
            ("audio", "level") => Some(Self::Level),
            ("audio", "volume") => Some(Self::Volume),
            ("audio", "muted") => Some(Self::Muted),
            ("weather", name) => weather::Key::parse(name).map(Self::Weather),
            ("recycle", name) => recycle::Key::parse(name).map(Self::Recycle),
            _ => None,
        }
    }

    pub fn source(self) -> Source {
        match self {
            Self::Music(_) => Source::Music,
            Self::Level | Self::Volume | Self::Muted => Source::Audio,
            Self::Weather(_) => Source::Weather,
            Self::Recycle(_) => Source::Recycle,
        }
    }

    /// Whether `number` may return something.
    pub fn numeric(self) -> bool {
        match self {
            Self::Music(key) => key.numeric(),
            Self::Level | Self::Volume | Self::Muted => true,
            Self::Weather(key) => key.numeric(),
            Self::Recycle(_) => true,
        }
    }

    pub fn number(self, live: &Live) -> Option<f64> {
        match self {
            Self::Music(key) => key.number(&live.music),
            Self::Level => Some(live.spectrum.level().into()),
            Self::Volume => live.spectrum.volume.map(|v| f64::from(v) * 100.),
            Self::Muted => live
                .spectrum
                .volume
                .map(|_| if live.spectrum.muted { 1. } else { 0. }),
            Self::Weather(key) => key.number(&live.weather),
            Self::Recycle(key) => key.number(&live.recycle),
        }
    }

    /// Natural scale: minimum and maximum.
    pub fn range(self) -> Option<(f64, f64)> {
        match self {
            Self::Music(key) => key.range(),
            Self::Level | Self::Volume => Some((0., 100.)),
            Self::Muted => Some((0., 1.)),
            Self::Weather(key) => key.range(),
            Self::Recycle(_) => None,
        }
    }

    /// Value and unit. `None` if it is unknown, and an empty value if there is
    /// nothing to say, such as the title while nothing plays.
    pub fn text(self, live: &Live, fahrenheit: bool) -> Option<(String, String)> {
        match self {
            Self::Music(key) => key.text(&live.music),
            Self::Level => Some((format!("{:.0}", live.spectrum.level()), "%".into())),
            Self::Volume => Some((format!("{:.0}", self.number(live)?), "%".into())),
            Self::Muted => Some((format!("{:.0}", self.number(live)?), String::new())),
            Self::Weather(key) => key.text(&live.weather, fahrenheit),
            Self::Recycle(key) => key.text(&live.recycle),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_ends_when_nobody_needs_it() {
        let (tx, rx) = mpsc::channel();
        let running = Running::<u32>::start(Source::Music, move |outlet| {
            outlet.publish(7);
            tx.send(()).unwrap();
            while outlet.wait(Duration::from_secs(60)) {}
            tx.send(()).unwrap();
        });
        rx.recv().unwrap();
        assert_eq!(running.read(), 7);
        drop(running);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(()));
    }

    #[test]
    fn the_volume_is_known_only_with_a_device() {
        let volume = Key::parse("audio.volume").unwrap();
        let muted = Key::parse("audio.muted").unwrap();
        assert_eq!(volume.source(), Source::Audio);
        let mut live = Live::default();
        assert_eq!(volume.number(&live), None);
        assert_eq!(muted.text(&live, false), None);
        live.spectrum.volume = Some(0.37);
        live.spectrum.muted = true;
        assert_eq!(volume.text(&live, false), Some(("37".into(), "%".into())));
        assert_eq!(muted.number(&live), Some(1.));
        assert_eq!(muted.range(), Some((0., 1.)));
    }

    #[test]
    fn only_what_is_wanted_runs() {
        let mut sources = Sources::new(PathBuf::new());
        let mut wanted = Wanted::default();
        wanted.add(Source::Weather);
        sources.want(wanted, "  ");
        assert!(sources.weather.is_none(), "there is no city");
        assert!(sources.music.is_none() && sources.audio.is_none());
    }
}
