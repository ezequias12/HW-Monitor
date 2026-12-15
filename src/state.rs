//! Latest readings plus one minute of history. Written by the worker, read by
//! the UI thread.
use crate::metrics::{Metric, Reading, Section, Table};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub const WINDOW: Duration = Duration::from_secs(60);

pub type History = VecDeque<(Instant, f32)>;

pub struct State {
    pub readings: Table<Reading>,
    pub history: Table<History>,
    pub names: Vec<(Section, String)>,
}

impl State {
    pub fn new() -> Self {
        Self {
            readings: Table::filled(Reading::missing("Sin lectura todavía")),
            history: Table::filled(History::new()),
            names: Vec::new(),
        }
    }

    pub fn push(&mut self, now: Instant, readings: Table<Reading>, wanted: &Table<bool>) {
        for &m in Metric::ALL {
            let history = &mut self.history[m];
            if !wanted[m] {
                // A fresh deque also returns the memory.
                *history = History::new();
                continue;
            }
            while history
                .front()
                .is_some_and(|(t, _)| now.duration_since(*t) > WINDOW)
            {
                history.pop_front();
            }
            if let Some(v) = readings[m].number() {
                history.push_back((now, v as f32));
            }
        }
        self.readings = readings;
    }

    pub fn name(&self, section: Section) -> &str {
        self.names
            .iter()
            .find(|(s, _)| *s == section)
            .map_or("", |(_, n)| n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Metric::{CpuLoad, CpuTemp};

    #[test]
    fn history_keeps_one_minute_and_only_enabled_numbers() {
        let mut state = State::new();
        let mut wanted = Table::filled(false);
        wanted[CpuLoad] = true;
        let start = Instant::now();
        for i in 0..1000 {
            let mut r = Table::filled(Reading::Value(1.));
            if i % 2 == 0 {
                r[CpuLoad] = Reading::missing("x");
            }
            state.push(start + Duration::from_millis(500 * i), r, &wanted);
        }
        assert!((59..=61).contains(&state.history[CpuLoad].len()));
        assert!(state.history[CpuTemp].is_empty());
        wanted[CpuLoad] = false;
        state.push(Instant::now(), Table::filled(Reading::Value(1.)), &wanted);
        assert!(state.history[CpuLoad].is_empty());
    }
}
