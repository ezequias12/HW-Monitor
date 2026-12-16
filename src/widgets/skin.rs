//! `skin.toml`: reading and validation. A skin is data, never code. The format
//! is described in `docs/formato-skin.md`.
use super::{
    scene::{Align, Area, Font, Rgba},
    value::{Key, Template},
};
use crate::metrics::Metric;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub const FILE: &str = "skin.toml";

#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub name: String,
    pub author: String,
    pub license: String,
    pub description: String,
    pub size: [f32; 2],
    /// In the order of the file.
    pub vars: Vec<Var>,
    pub meters: Vec<Meter>,
    /// Typefaces of the `fonts` folder, sorted by path.
    pub fonts: Vec<PathBuf>,
}

/// A value that the user may change for each widget.
#[derive(Clone, Debug, PartialEq)]
pub struct Var {
    pub name: String,
    pub label: String,
    /// The one in the file.
    pub default: String,
    /// The one in use.
    pub value: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meter {
    /// Width and height are zero when the skin does not give them.
    pub area: Area,
    pub shape: Shape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Fixed(Rgba),
    /// Follows the thresholds of a metric. The colour is for the normal level.
    Level(Metric, Rgba),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Right,
    Left,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    #[default]
    Contain,
    Cover,
    Fill,
}

/// A number and the values that mean empty and full.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gauge {
    pub key: Key,
    pub min: f64,
    pub max: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Text {
        text: Template,
        font: Font,
        color: Ink,
        align: Align,
    },
    Box {
        fill: Option<Ink>,
        radius: f32,
        border: Option<(Ink, f32)>,
    },
    Bar {
        source: Gauge,
        color: Ink,
        back: Option<Ink>,
        radius: f32,
        direction: Direction,
    },
    Line {
        source: Metric,
        color: Ink,
        width: f32,
        fill: Option<Ink>,
    },
    Image {
        file: PathBuf,
        opacity: f32,
        fit: Fit,
    },
}

impl Skin {
    /// Reads the skin in `dir`. `vars` replaces values by name; the names that
    /// the skin does not have are ignored. The error names the file and line.
    pub fn load(dir: &Path, vars: &BTreeMap<String, String>) -> Result<Self, String> {
        let _ = (dir, vars);
        Err(String::new())
    }
}
