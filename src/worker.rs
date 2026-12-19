//! One thread owns every sensor. It never touches the UI: it updates the
//! shared state and tells the event loop that there is something new.
use crate::{desktop, metrics::Table, sensors::Sensors, settings::Settings, state::State};
use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

pub enum Request {
    Settings(Box<Settings>),
    Pause(bool),
    /// Nothing that shows metrics is in sight. Unlike a pause, the user did
    /// not ask for it and does not see it.
    Sleep(bool),
    /// Metrics shown by the open widgets.
    Widgets(Table<bool>),
}

#[derive(Clone)]
pub struct Shared(Arc<Mutex<State>>);

impl Shared {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(State::new())))
    }

    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn start(settings: &Settings, state: Shared) -> Sender<Request> {
    let (tx, rx) = mpsc::channel();
    let mut shown = settings.wanted();
    let mut widgets = Table::filled(false);
    let mut interval = Duration::from_millis(settings.interval_ms);
    thread::spawn(move || {
        let mut sensors = Sensors::new();
        let mut paused = false;
        let mut asleep = false;
        let mut next = Instant::now();
        loop {
            let wanted = shown.or(&widgets);
            let wait = if paused || asleep {
                Duration::from_secs(3600)
            } else {
                next.saturating_duration_since(Instant::now())
            };
            match rx.recv_timeout(wait) {
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Request::Pause(value)) => {
                    paused = value;
                    next = Instant::now();
                    continue;
                }
                Ok(Request::Sleep(value)) => {
                    asleep = value;
                    next = Instant::now();
                    continue;
                }
                Ok(Request::Widgets(table)) => {
                    let changed = shown.or(&table) != wanted;
                    widgets = table;
                    if changed {
                        next = Instant::now();
                    }
                    continue;
                }
                Ok(Request::Settings(s)) => {
                    shown = s.wanted();
                    let changed = shown.or(&widgets) != wanted;
                    interval = Duration::from_millis(s.interval_ms);
                    // A metric that was just enabled shows up right away.
                    let now = Instant::now();
                    next = if changed {
                        now
                    } else {
                        next.min(now + interval)
                    };
                    continue;
                }
            }
            if paused || asleep {
                continue;
            }
            let readings = sensors.sample(wanted.clone());
            let now = Instant::now();
            {
                let mut state = state.lock();
                state.names = sensors.names();
                state.push(now, readings, &wanted);
            }
            desktop::tick();
            // Skip missed ticks (sleep, hibernation) instead of catching up.
            next = (next + interval).max(now + interval / 2);
        }
    });
    tx
}
