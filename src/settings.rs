//! `config.json` beside the executable. Missing or invalid fields fall back to
//! their defaults, unknown ones are preserved, and a file that is not valid
//! JSON is never overwritten.
use crate::{
    metrics::{Kind, Metric, Reading, Table},
    widgets::place::Anchor,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    ops::RangeInclusive,
    path::Path,
};
use tempfile::NamedTempFile;

const LIMIT: u64 = 256 * 1024;
pub const INTERVALS: [u64; 4] = [500, 1000, 2000, 5000];
pub const OPACITY: RangeInclusive<u8> = 10..=100;
pub const SCALE: RangeInclusive<u16> = 50..=300;
pub const MAX_WIDGETS: usize = 32;
const MAX_LAYOUTS: usize = 12;
/// Farther than any real desktop, and small enough to scale without overflow.
const MAX_OFFSET: i64 = 20_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub panel: bool,
    pub tray: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// The metric has no thresholds or no value.
    #[default]
    None,
    Normal,
    High,
    Critical,
}

/// `[high, critical]` per family. Temperatures are stored in Celsius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    pub load: [f64; 2],
    pub temperature: [f64; 2],
    pub memory: [f64; 2],
}

impl Thresholds {
    pub fn level(&self, metric: Metric, reading: &Reading) -> Level {
        use Metric::{CpuLoad, DgpuLoad, IgpuLoad};
        let [high, critical] = match metric.kind() {
            Kind::Celsius => self.temperature,
            Kind::Bytes => self.memory,
            Kind::Percent if matches!(metric, CpuLoad | DgpuLoad | IgpuLoad) => self.load,
            _ => return Level::None,
        };
        match reading.number() {
            None => Level::None,
            Some(v) if v >= critical => Level::Critical,
            Some(v) if v >= high => Level::High,
            Some(_) => Level::Normal,
        }
    }

    /// Moves one limit and pushes the other so that high < critical holds.
    pub fn step(&mut self, index: usize, delta: f64) {
        let pair = match index / 2 {
            0 => &mut self.load,
            1 => &mut self.temperature,
            _ => &mut self.memory,
        };
        if index.is_multiple_of(2) {
            pair[0] = (pair[0] + delta).clamp(5., 95.);
            pair[1] = pair[1].max(pair[0] + 5.);
        } else {
            pair[1] = (pair[1] + delta).clamp(10., 100.);
            pair[0] = pair[0].min(pair[1] - 5.);
        }
    }
}

/// Where a widget sits relative to other windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    #[default]
    Desktop,
    Bottom,
    Normal,
    Top,
}

impl Layer {
    pub const ALL: [Layer; 4] = [Layer::Desktop, Layer::Bottom, Layer::Normal, Layer::Top];

    /// Stable name for the saved configuration, so it must not change.
    pub fn key(self) -> &'static str {
        match self {
            Layer::Desktop => "desktop",
            Layer::Bottom => "bottom",
            Layer::Normal => "normal",
            Layer::Top => "top",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|layer| layer.key() == key)
    }
}

/// One open widget.
#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    pub skin: String,
    /// Device name of the monitor. Empty means the primary one.
    pub monitor: String,
    pub anchor: Anchor,
    /// Logical pixels from the anchor.
    pub offset: [i32; 2],
    pub layer: Layer,
    /// Percent.
    pub opacity: u8,
    /// Percent.
    pub scale: u16,
    pub locked: bool,
    pub click_through: bool,
    /// Values that replace the ones in the skin.
    pub vars: BTreeMap<String, String>,
}

impl Widget {
    pub fn new(skin: &str) -> Self {
        Self {
            skin: skin.into(),
            monitor: String::new(),
            anchor: Anchor::TopRight,
            offset: [24, 24],
            layer: Layer::Desktop,
            opacity: 100,
            scale: 100,
            locked: false,
            click_through: false,
            vars: BTreeMap::new(),
        }
    }

    /// `None` when the entry does not name a usable skin.
    fn load(v: &Value) -> Option<Self> {
        let base = Self::new(v["skin"].as_str().filter(|name| valid_skin(name))?);
        let flag = |v: &Value, fallback: bool| v.as_bool().unwrap_or(fallback);
        let offset = |v: &Value| integer(v).map(|n| n.clamp(-MAX_OFFSET, MAX_OFFSET) as i32);
        Some(Self {
            monitor: v["monitor"].as_str().unwrap_or(&base.monitor).into(),
            anchor: v["anchor"]
                .as_str()
                .and_then(Anchor::parse)
                .unwrap_or(base.anchor),
            offset: match v["offset"].as_array().map(Vec::as_slice) {
                Some([x, y]) => offset(x).zip(offset(y)).map(|(x, y)| [x, y]),
                _ => None,
            }
            .unwrap_or(base.offset),
            layer: v["layer"]
                .as_str()
                .and_then(Layer::parse)
                .unwrap_or(base.layer),
            opacity: integer(&v["opacity"]).map_or(base.opacity, |n| {
                n.clamp((*OPACITY.start()).into(), (*OPACITY.end()).into()) as u8
            }),
            scale: integer(&v["scale"]).map_or(base.scale, |n| {
                n.clamp((*SCALE.start()).into(), (*SCALE.end()).into()) as u16
            }),
            locked: flag(&v["locked"], base.locked),
            click_through: flag(&v["click_through"], base.click_through),
            vars: v["vars"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.into())))
                .collect(),
            ..base
        })
    }

    fn json(&self) -> Value {
        json!({
            "skin": self.skin,
            "monitor": self.monitor,
            "anchor": self.anchor.key(),
            "offset": self.offset,
            "layer": self.layer.key(),
            "opacity": self.opacity,
            "scale": self.scale,
            "locked": self.locked,
            "click_through": self.click_through,
            "vars": self.vars,
        })
    }
}

/// Folder under `skins`, up to three levels deep ("cpu", "vercel/reloj", "local/pack/cpu").
pub fn valid_skin(name: &str) -> bool {
    // The name comes from an editable file and becomes a path, so it must not
    // be able to leave the folder.
    let valid = |part: &str| {
        (1..=64).contains(&part.chars().count())
            && !part.starts_with('.')
            && !part.ends_with(['.', ' '])
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
    };
    name.split('/').count() <= 3 && name.split('/').all(valid)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub interval_ms: u64,
    pub fahrenheit: bool,
    /// Where the weather is asked for. Without one nobody is asked.
    pub city: String,
    /// Looks for a new version once a day.
    pub check_updates: bool,
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub dynamic_icon: bool,
    pub metrics: Table<Place>,
    pub thresholds: Thresholds,
    /// The ones on screen.
    pub widgets: Vec<Widget>,
    /// Saved sets of widgets. The one in use is only brought up to date when
    /// another one replaces it.
    pub layouts: BTreeMap<String, Vec<Widget>>,
    /// Name of the one in use, or empty.
    pub layout: String,
}

impl Default for Settings {
    fn default() -> Self {
        let mut metrics = Table::filled(Place {
            panel: false,
            tray: false,
        });
        for &m in Metric::ALL {
            metrics[m] = Place {
                panel: m.default_on(),
                tray: m.default_on(),
            };
        }
        Self {
            interval_ms: 1000,
            fahrenheit: false,
            city: String::new(),
            check_updates: false,
            start_with_windows: false,
            start_minimized: true,
            dynamic_icon: true,
            metrics,
            thresholds: Thresholds {
                load: [70., 90.],
                temperature: [70., 85.],
                memory: [75., 90.],
            },
            widgets: Vec::new(),
            layouts: BTreeMap::new(),
            layout: String::new(),
        }
    }
}

fn read(path: &Path) -> Result<Value, String> {
    let file = match crate::files::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(json!({})),
        Err(e) => return Err(format!("No se puede leer config.json: {e}")),
    };
    let mut data = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("No se puede leer config.json: {e}"))?;
    if data.len() as u64 > LIMIT {
        return Err("config.json supera los 256 KiB.".into());
    }
    serde_json::from_slice::<Value>(&data)
        .ok()
        .filter(Value::is_object)
        .ok_or_else(|| "config.json no es JSON válido. Corregilo o borralo.".into())
}

fn pair(v: &Value, fallback: [f64; 2]) -> [f64; 2] {
    serde_json::from_value::<[f64; 2]>(v.clone())
        .ok()
        .filter(|[high, critical]| *high > 0. && high < critical && *critical <= 100.)
        .unwrap_or(fallback)
}

/// The name of a city, without what could not be part of one.
pub fn city(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    text.trim().chars().take(80).collect()
}

fn integer(v: &Value) -> Option<i64> {
    // Integers above i64::MAX are still integers: saturate so they get clamped.
    v.as_i64().or_else(|| v.as_u64().map(|_| i64::MAX))
}

fn widgets(v: &Value) -> Vec<Widget> {
    let list = v.as_array().into_iter().flatten();
    list.filter_map(Widget::load).take(MAX_WIDGETS).collect()
}

fn valid_layout(name: &str) -> bool {
    (1..=40).contains(&name.chars().count())
        && name.trim() == name
        && !name.contains(char::is_control)
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = read(path)?;
        let layouts: BTreeMap<_, _> = raw["layouts"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(name, _)| valid_layout(name))
            .map(|(name, list)| (name.clone(), widgets(list)))
            .take(MAX_LAYOUTS)
            .collect();
        let layout = raw["layout"].as_str().unwrap_or_default();
        let base = Self::default();
        let flag = |v: &Value, fallback: bool| v.as_bool().unwrap_or(fallback);
        let mut metrics = base.metrics.clone();
        for &m in Metric::ALL {
            let v = &raw["metrics"][m.key()];
            metrics[m] = Place {
                panel: flag(&v["panel"], metrics[m].panel),
                tray: flag(&v["tray"], metrics[m].tray),
            };
        }
        let limits = &raw["thresholds"];
        Ok(Self {
            interval_ms: raw["interval_ms"]
                .as_u64()
                .filter(|n| INTERVALS.contains(n))
                .unwrap_or(base.interval_ms),
            fahrenheit: raw["temperature_unit"] == "F",
            city: city(raw["weather_city"].as_str().unwrap_or_default()),
            check_updates: flag(&raw["check_updates"], base.check_updates),
            start_with_windows: flag(&raw["start_with_windows"], base.start_with_windows),
            start_minimized: flag(&raw["start_minimized"], base.start_minimized),
            dynamic_icon: flag(&raw["dynamic_icon"], base.dynamic_icon),
            metrics,
            thresholds: Thresholds {
                load: pair(&limits["load"], base.thresholds.load),
                temperature: pair(&limits["temperature"], base.thresholds.temperature),
                memory: pair(&limits["memory"], base.thresholds.memory),
            },
            widgets: widgets(&raw["widgets"]),
            layout: if layouts.contains_key(layout) {
                layout.into()
            } else {
                base.layout
            },
            layouts,
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut raw = read(path)?;
        raw["version"] = json!(1);
        raw["interval_ms"] = json!(self.interval_ms);
        raw["temperature_unit"] = json!(if self.fahrenheit { "F" } else { "C" });
        raw["weather_city"] = json!(self.city);
        raw["check_updates"] = json!(self.check_updates);
        raw["start_with_windows"] = json!(self.start_with_windows);
        raw["start_minimized"] = json!(self.start_minimized);
        raw["dynamic_icon"] = json!(self.dynamic_icon);
        if !raw["metrics"].is_object() {
            raw["metrics"] = json!({});
        }
        for &m in Metric::ALL {
            let Place { panel, tray } = self.metrics[m];
            raw["metrics"][m.key()] = json!({ "panel": panel, "tray": tray });
        }
        let t = &self.thresholds;
        raw["thresholds"] =
            json!({ "load": t.load, "temperature": t.temperature, "memory": t.memory });
        let list = |widgets: &[Widget]| widgets.iter().map(Widget::json).collect::<Value>();
        raw["widgets"] = list(&self.widgets);
        raw["layout"] = json!(self.layout);
        raw["layouts"] = self
            .layouts
            .iter()
            .map(|(name, widgets)| (name.clone(), list(widgets)))
            .collect();
        let data = serde_json::to_string_pretty(&raw).map_err(|e| e.to_string())? + "\n";
        atomic_write(path, data.as_bytes())
            .map_err(|e| format!("No se puede guardar config.json: {e}"))
    }

    /// Replaces the widgets with a saved set, after saving the current ones.
    pub fn use_layout(&mut self, name: &str) {
        let Some(next) = self.layouts.get(name).cloned() else {
            return;
        };
        if name == self.layout {
            return;
        }
        let current = std::mem::replace(&mut self.widgets, next);
        if let Some(saved) = self.layouts.get_mut(&self.layout) {
            *saved = current;
        }
        self.layout = name.into();
    }

    /// Saves the current widgets with this name, which becomes the one in use.
    pub fn save_layout(&mut self, name: &str) {
        let name = name.trim();
        let full = self.layouts.len() >= MAX_LAYOUTS && !self.layouts.contains_key(name);
        if full || !valid_layout(name) {
            return;
        }
        if let Some(saved) = self.layouts.get_mut(&self.layout) {
            saved.clone_from(&self.widgets);
        }
        self.layouts.insert(name.into(), self.widgets.clone());
        self.layout = name.into();
    }

    /// Forgets a saved set. The widgets on screen stay.
    pub fn delete_layout(&mut self, name: &str) {
        self.layouts.remove(name);
        if self.layout == name {
            self.layout.clear();
        }
    }

    /// Closes every widget. The layout in use keeps them, so choosing it again
    /// opens them as they were.
    pub fn close_layout(&mut self) {
        if let Some(saved) = self.layouts.get_mut(&self.layout) {
            saved.clone_from(&self.widgets);
        }
        self.widgets.clear();
        self.layout.clear();
    }

    /// Metrics worth reading: shown in the panel, the popup or both.
    pub fn wanted(&self) -> Table<bool> {
        let mut wanted = Table::filled(false);
        for &m in Metric::ALL {
            wanted[m] = self.metrics[m].panel || self.metrics[m].tray;
        }
        wanted
    }
}

fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut tmp = NamedTempFile::new_in(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Metric::{CpuLoad, CpuPower, DgpuFan, Ram};
    use std::fs;

    #[test]
    fn panel_and_tray_toggles_are_independent_and_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut s = Settings::load(&path).unwrap();
        assert_eq!(s, Settings::default());
        s.metrics[CpuLoad].panel = false;
        s.metrics[CpuPower].tray = true;
        s.fahrenheit = true;
        s.city = city(" Río Cuarto\n");
        assert_eq!(s.city, "Río Cuarto");
        s.interval_ms = 500;
        s.save(&path).unwrap();
        let loaded = Settings::load(&path).unwrap();
        assert_eq!(loaded, s);
        assert_eq!(
            loaded.metrics[CpuLoad],
            Place {
                panel: false,
                tray: true
            }
        );
        assert_eq!(
            loaded.metrics[CpuPower],
            Place {
                panel: false,
                tray: true
            }
        );
        assert!(loaded.wanted()[CpuLoad]);
        assert!(!loaded.wanted()[DgpuFan]);
    }

    #[test]
    fn bad_fields_use_defaults_and_bad_files_are_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(
            &path,
            r#"{"interval_ms":3,"thresholds":{"load":[90,10]},"metrics":{"cpu.load":7},"mine":1}"#,
        )
        .unwrap();
        let s = Settings::load(&path).unwrap();
        assert_eq!(s, Settings::default());
        s.save(&path).unwrap();
        assert_eq!(read(&path).unwrap()["mine"], 1);
        fs::write(&path, "oops").unwrap();
        assert!(Settings::load(&path).is_err());
        assert!(s.save(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "oops");
    }

    #[test]
    fn levels_follow_the_thresholds_of_each_family() {
        let t = Settings::default().thresholds;
        assert_eq!(t.level(CpuLoad, &Reading::Value(69.9)), Level::Normal);
        assert_eq!(t.level(CpuLoad, &Reading::Value(70.)), Level::High);
        assert_eq!(t.level(CpuLoad, &Reading::Value(90.)), Level::Critical);
        assert_eq!(
            t.level(
                Ram,
                &Reading::Used {
                    used: 8.,
                    total: 10.
                }
            ),
            Level::High
        );
        assert_eq!(t.level(DgpuFan, &Reading::Value(100.)), Level::None);
        assert_eq!(t.level(CpuLoad, &Reading::missing("x")), Level::None);
    }

    #[test]
    fn thresholds_never_cross() {
        let mut t = Settings::default().thresholds;
        for _ in 0..30 {
            t.step(0, 5.);
        }
        assert_eq!(t.load, [95., 100.]);
        for _ in 0..30 {
            t.step(1, -5.);
        }
        assert_eq!(t.load, [5., 10.]);
    }

    #[test]
    fn widgets_survive_a_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let first = Widget {
            skin: "cpu".into(),
            monitor: r"\\.\DISPLAY5".into(),
            anchor: Anchor::BottomLeft,
            offset: [-8, 300],
            layer: Layer::Top,
            opacity: 55,
            scale: 150,
            locked: true,
            click_through: true,
            vars: BTreeMap::from([("accent".into(), "#5ad1ff".into())]),
        };
        let second = Widget {
            skin: "local/Reloj analógico".into(),
            monitor: r"\\.\DISPLAY1".into(),
            anchor: Anchor::Center,
            offset: [0, -40],
            layer: Layer::Bottom,
            opacity: 10,
            scale: 300,
            vars: BTreeMap::new(),
            ..first.clone()
        };
        let s = Settings {
            widgets: vec![first, second],
            ..Settings::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
        assert_eq!(read(&path).unwrap()["widgets"][1]["vars"], json!({}));
    }

    #[test]
    fn layouts_keep_their_own_widgets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut s = Settings {
            widgets: vec![Widget::new("a")],
            ..Settings::default()
        };
        s.save_layout(" Trabajo ");
        s.save_layout("Juego");
        assert_eq!(s.layout, "Juego");
        s.widgets.push(Widget::new("b"));
        s.use_layout("Trabajo");
        assert_eq!(s.widgets.len(), 1);
        s.widgets.clear();
        s.save(&path).unwrap();
        s = Settings::load(&path).unwrap();
        s.use_layout("no existe");
        s.use_layout("Juego");
        assert_eq!(s.widgets.len(), 2);
        assert!(s.layouts["Trabajo"].is_empty());
        s.delete_layout("Juego");
        assert_eq!((s.layout.as_str(), s.widgets.len()), ("", 2));
        for bad in ["", "  ", "a\nb", &"x".repeat(41)] {
            s.save_layout(bad);
        }
        for i in 0..20 {
            s.save_layout(&i.to_string());
        }
        assert_eq!(s.layouts.len(), MAX_LAYOUTS);
    }

    #[test]
    fn closing_keeps_the_layout_to_open_it_again() {
        let mut s = Settings {
            widgets: vec![Widget::new("a"), Widget::new("b")],
            ..Settings::default()
        };
        s.save_layout("Trabajo");
        s.widgets.push(Widget::new("c"));
        s.close_layout();
        assert!(s.widgets.is_empty());
        assert_eq!(s.layout, "");
        assert_eq!(s.layouts["Trabajo"].len(), 3);
        s.use_layout("Trabajo");
        assert_eq!(s.widgets.len(), 3);
        assert_eq!(s.layout, "Trabajo");

        let mut t = Settings {
            widgets: vec![Widget::new("a")],
            ..Settings::default()
        };
        t.close_layout();
        assert!(t.widgets.is_empty());
        assert!(t.layouts.is_empty());
        assert_eq!(t.layout, "");
    }

    #[test]
    fn bad_widgets_are_skipped_and_bad_fields_are_repaired() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(
            &path,
            r#"{"widgets":[7, {"skin":"../x"}, {"skin":"cpu","opacity":0,"scale":9999,
                "offset":[999999,1],"layer":"x","anchor":3,"vars":{"a":"1","b":2}}]}"#,
        )
        .unwrap();
        assert_eq!(
            Settings::load(&path).unwrap().widgets,
            [Widget {
                opacity: 10,
                scale: 300,
                offset: [20_000, 1],
                vars: BTreeMap::from([("a".into(), "1".into())]),
                ..Widget::new("cpu")
            }]
        );
    }

    #[test]
    fn skin_names_cannot_leave_the_skins_folder() {
        for name in ["cpu", "vercel/reloj", "local/Mond", "local/pack/Reloj"] {
            assert!(valid_skin(name), "{name}");
        }
        for name in ["", "a/b/c/d", "..", "local/..", "C:/x", "a\\b", "/x", "x/"] {
            assert!(!valid_skin(name), "{name}");
        }
    }
}
