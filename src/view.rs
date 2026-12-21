//! Turns readings into the strings, levels and curves that Slint displays.
use crate::{
    Line, MetricView, SectionView,
    metrics::{Kind, Metric, Reading, Section, Table},
    sensors::NVIDIA_ABSENT,
    settings::{Level, Place, Settings},
    state::{History, State, WINDOW},
};
use slint::{Model, ModelRc, VecModel};
use std::{fmt::Write, rc::Rc, time::Instant};

const MIB: f64 = 1024. * 1024.;
const GIB: f64 = 1024. * MIB;

fn decimal(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// Value, unit and an optional remark.
pub fn text(metric: Metric, reading: &Reading, fahrenheit: bool) -> (String, String, String) {
    let simple = |value: String, unit: &str| (value, unit.to_owned(), String::new());
    match (reading, metric.kind()) {
        (Reading::Missing(_), _) => simple("N/D".into(), ""),
        (Reading::Text(t), _) => simple(t.clone(), ""),
        (Reading::Used { used, total }, _) => (
            decimal(used / GIB),
            format!("/ {} GB", decimal(total / GIB)),
            format!("{:.0} %", reading.number().unwrap_or(0.)),
        ),
        (Reading::Value(v), kind) => match kind {
            Kind::Celsius if fahrenheit => simple(format!("{:.0}", v * 1.8 + 32.), "°F"),
            Kind::Celsius => simple(format!("{v:.0}"), "°C"),
            Kind::Megahertz if *v < 1. => ("0".into(), "MHz".into(), "en reposo".into()),
            Kind::Megahertz => simple(format!("{v:.0}"), "MHz"),
            Kind::Watts => simple(decimal(*v), "W"),
            Kind::BytesPerSecond if *v < MIB => simple(format!("{:.0}", v / 1024.), "KB/s"),
            Kind::BytesPerSecond => simple(decimal(v / MIB), "MB/s"),
            _ => simple(format!("{v:.0}"), "%"),
        },
    }
}

/// Point of a curve in a 600 x 100 box: ten units per second, newest on the
/// right, y growing downwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Connected to the previous point. False for the first one and after a gap.
    pub joined: bool,
    pub x: f32,
    pub y: f32,
}

/// Interruptions longer than three intervals leave a gap.
pub fn points(
    history: &History,
    kind: Kind,
    interval_ms: u64,
    now: Instant,
) -> impl Iterator<Item = Point> + '_ {
    let (low, high) = match kind {
        Kind::Percent | Kind::Bytes => (0., 100.),
        Kind::Celsius => (20., 100.),
        _ => {
            let top = history.iter().map(|p| p.1).fold(0., f32::max);
            // The margin keeps a steady signal away from the top edge.
            (0., if top > 0. { top * 1.15 } else { 1. })
        }
    };
    let mut last: Option<Instant> = None;
    history.iter().filter_map(move |&(at, v)| {
        let age = now.saturating_duration_since(at);
        if age > WINDOW {
            return None;
        }
        let joined =
            last.is_some_and(|l| at.duration_since(l).as_millis() as u64 <= interval_ms * 3 + 500);
        let x = 600. - age.as_secs_f32() * 10.;
        let y = 100. - ((v - low) / (high - low)).clamp(0., 1.) * 100.;
        last = Some(at);
        Some(Point { joined, x, y })
    })
}

/// Path text of `points`: `M` starts a new piece, `L` continues the previous one.
fn curve(history: &History, kind: Kind, interval_ms: u64, now: Instant) -> String {
    let mut path = String::with_capacity(history.len() * 14);
    for Point { joined, x, y } in points(history, kind, interval_ms, now) {
        let _ = write!(path, "{}{x:.0} {y:.0}", if joined { "L" } else { "M" });
    }
    path
}

/// Level bar of the popup, for the metrics that have a natural scale.
fn fill(kind: Kind, reading: &Reading) -> f32 {
    match (kind, reading.number()) {
        (Kind::Percent | Kind::Bytes | Kind::Celsius, Some(v)) => v as f32 / 100.,
        _ => -1.,
    }
}

fn lines(text: &str) -> Vec<Line> {
    text.lines()
        .map(|l| {
            let (left, right) = l.split_once('\t').unwrap_or((l, ""));
            Line {
                left: left.into(),
                right: right.into(),
            }
        })
        .collect()
}

fn metric_view(state: &State, s: &Settings, m: Metric, now: Instant) -> MetricView {
    let reading = &state.readings[m];
    let (value, unit, detail) = text(m, reading, s.fahrenheit);
    let is_text = matches!(reading, Reading::Text(_));
    MetricView {
        label: m.label().into(),
        value: if is_text {
            "".into()
        } else {
            value.as_str().into()
        },
        unit: unit.into(),
        detail: detail.into(),
        level: s.thresholds.level(m, reading) as i32,
        path: curve(&state.history[m], m.kind(), s.interval_ms, now).into(),
        reason: match reading {
            Reading::Missing(reason) => reason.into(),
            _ => "".into(),
        },
        lines: if is_text {
            ModelRc::new(VecModel::from(lines(&value)))
        } else {
            ModelRc::default()
        },
        wide: m.kind() == Kind::Text,
        fill: fill(m.kind(), reading),
    }
}

/// Section models that are updated in place. Replacing them on every tick
/// would recreate all the elements and repaint the whole window.
#[derive(Default)]
pub struct Sections {
    shape: Vec<(Section, Vec<Metric>, String)>,
    rows: Vec<Rc<VecModel<MetricView>>>,
    pub model: Rc<VecModel<SectionView>>,
}

impl Sections {
    pub fn update(&mut self, state: &State, s: &Settings, shown: impl Fn(&Place) -> bool) {
        let now = Instant::now();
        let shape: Vec<_> = Section::ALL
            .into_iter()
            .filter_map(|section| {
                let metrics: Vec<_> = Metric::ALL
                    .iter()
                    .copied()
                    .filter(|m| m.section() == section && shown(&s.metrics[*m]))
                    .collect();
                if metrics.is_empty() {
                    return None;
                }
                if section == Section::Dgpu
                    && metrics
                        .iter()
                        .all(|&m| state.readings[m] == Reading::missing(NVIDIA_ABSENT))
                {
                    return None;
                }
                Some((section, metrics, state.name(section).to_owned()))
            })
            .collect();
        let same = shape == self.shape;
        if !same {
            self.rows = shape.iter().map(|_| Rc::default()).collect();
        }
        for ((_, metrics, _), rows) in shape.iter().zip(&self.rows) {
            for (i, &m) in metrics.iter().enumerate() {
                let view = metric_view(state, s, m, now);
                if same && rows.row_data(i).as_ref() != Some(&view) {
                    rows.set_row_data(i, view);
                } else if !same {
                    rows.push(view);
                }
            }
        }
        if !same {
            let sections: Vec<_> = shape
                .iter()
                .zip(&self.rows)
                .map(|((section, metrics, name), rows)| SectionView {
                    id: *section as i32,
                    title: section.title().into(),
                    short: section.short().into(),
                    name: name.as_str().into(),
                    tiles: metrics.iter().filter(|m| m.kind() != Kind::Text).count() as i32,
                    metrics: rows.clone().into(),
                })
                .collect();
            self.model.set_vec(sections);
            self.shape = shape;
        }
    }
}

/// Worst level among the metrics shown in the tray.
pub fn tray_level(readings: &Table<Reading>, s: &Settings) -> Level {
    Metric::ALL
        .iter()
        .filter(|m| s.metrics[**m].tray)
        .map(|m| s.thresholds.level(*m, &readings[*m]))
        .max()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Metric::*;
    use std::time::Duration;

    #[test]
    fn values_are_formatted_for_reading() {
        let show = |m, r: Reading| text(m, &r, false);
        let t = |a: &str, b: &str, c: &str| (a.to_owned(), b.to_owned(), c.to_owned());
        assert_eq!(show(CpuLoad, Reading::Value(12.4)), t("12", "%", ""));
        assert_eq!(show(CpuTemp, Reading::missing("x")), t("N/D", "", ""));
        assert_eq!(
            text(CpuTemp, &Reading::Value(50.), true),
            t("122", "°F", "")
        );
        assert_eq!(show(CpuPower, Reading::Value(6.66)), t("6,7", "W", ""));
        assert_eq!(
            show(IgpuClock, Reading::Value(0.)),
            t("0", "MHz", "en reposo")
        );
        assert_eq!(show(NetUp, Reading::Value(2048.)), t("2", "KB/s", ""));
        assert_eq!(
            show(
                Ram,
                Reading::Used {
                    used: 8. * GIB,
                    total: 16. * GIB
                }
            ),
            t("8,0", "/ 16,0 GB", "50 %")
        );
    }

    #[test]
    fn only_metrics_with_a_scale_have_a_level_bar() {
        assert_eq!(fill(Kind::Percent, &Reading::Value(50.)), 0.5);
        assert_eq!(
            fill(
                Kind::Bytes,
                &Reading::Used {
                    used: 1.,
                    total: 4.
                }
            ),
            0.25
        );
        assert!(fill(Kind::Megahertz, &Reading::Value(300.)) < 0.);
        assert!(fill(Kind::Percent, &Reading::missing("x")) < 0.);
    }

    #[test]
    fn curves_scale_by_kind_and_break_on_gaps() {
        let now = Instant::now();
        let start = now - Duration::from_secs(60);
        let h = History::from([
            (start, 0.),
            (start + Duration::from_secs(1), 50.),
            (start + Duration::from_secs(60), 100.),
        ]);
        assert_eq!(curve(&h, Kind::Percent, 1000, now), "M0 100L10 50M600 0");
        assert_eq!(curve(&History::new(), Kind::Percent, 1000, now), "");
    }

    #[test]
    fn points_keep_unrounded_values_and_break_on_gaps() {
        let now = Instant::now();
        let start = now - Duration::from_secs(60);
        let h = History::from([
            (start, 0.),
            (start + Duration::from_secs(1), 50.),
            (start + Duration::from_secs(60), 100.),
        ]);
        let got: Vec<Point> = points(&h, Kind::Percent, 1000, now).collect();
        let want: [(bool, f32, f32); 3] = [(false, 0., 100.), (true, 10., 50.), (false, 600., 0.)];
        assert_eq!(got.len(), want.len());
        for (p, (joined, x, y)) in got.iter().zip(want) {
            assert_eq!(p.joined, joined);
            assert!((p.x - x).abs() < 0.01, "x {} != {x}", p.x);
            assert!((p.y - y).abs() < 0.01, "y {} != {y}", p.y);
        }
    }

    #[test]
    fn models_are_updated_in_place_and_filtered_by_place() {
        let mut state = State::new();
        let mut s = Settings::default();
        let mut panel = Sections::default();
        panel.update(&state, &s, |p| p.panel);
        assert_eq!(panel.model.row_count(), 4);
        let rows = panel.rows[0].clone();
        assert_eq!(rows.row_data(0).unwrap().value, "N/D");
        state.readings[CpuLoad] = Reading::Value(95.);
        panel.update(&state, &s, |p| p.panel);
        assert_eq!(rows.row_data(0).unwrap().value, "95");
        assert_eq!(rows.row_data(0).unwrap().level, Level::Critical as i32);
        for m in [DgpuLoad, DgpuMemory, DgpuTemp, DgpuClock] {
            state.readings[m] = Reading::missing(NVIDIA_ABSENT);
        }
        panel.update(&state, &s, |p| p.panel);
        assert_eq!(panel.model.row_count(), 3);
        s.metrics[Ram].panel = false;
        panel.update(&state, &s, |p| p.panel);
        assert_eq!(panel.model.row_count(), 2);
        let mut popup = Sections::default();
        popup.update(&state, &s, |p| p.tray);
        assert_eq!(popup.model.row_count(), 3);
        assert_eq!(tray_level(&state.readings, &s), Level::Critical);
    }
}
