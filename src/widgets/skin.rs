//! `skin.toml`: reading and validation. A skin is data, never code. The format
//! is described in `docs/formato-skin.md`.
use super::{
    expr::Expr,
    outline::{self, Outline},
    scene::{Align, Area, Font, Gradient, Look, MAX_STOPS, Rgba, Shadow},
    value::{Data, Key, Template},
};
use crate::{
    files::linked,
    metrics::Metric,
    sources::{Source, Wanted, spectrum::BANDS},
};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use toml::{
    Spanned,
    de::{DeInteger, DeTable, DeValue},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub const FILE: &str = "skin.toml";
pub const PACK_FILE: &str = "pack.toml";
pub const TOKENS_FILE: &str = "tokens.toml";
const LIMIT: u64 = 256 * 1024;
/// For each image and typeface.
const ASSET_LIMIT: u64 = 8 * 1024 * 1024;
const MAX_FONTS: usize = 16;
/// Photos taken from the folder of a slideshow.
const MAX_SLIDES: usize = 1000;
const MAX_VARS: usize = 64;
const MAX_TOKENS: usize = 192;
const MAX_METERS: usize = 256;
/// Characters of a text, with its variables replaced.
const MAX_TEXT: usize = 1000;
/// Limits of radii and line widths.
const LENGTH: (f64, f64) = (0., 1000.);
/// Limits of angles, in degrees.
const TURN: (f64, f64) = (-360., 360.);

/// Metadata of a widget pack, read from `skins/<pack>/pack.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pack {
    pub name: String,
    pub description: String,
    pub style: String,
    /// Size of a new widget of this pack, in percent, within `settings::SCALE`.
    pub scale: Option<u16>,
    /// Optional category per widget folder name.
    pub categories: BTreeMap<String, String>,
}

impl Pack {
    /// Reads `pack.toml` in `dir`, or returns `None` if absent or invalid.
    pub fn load(dir: &Path) -> Option<Self> {
        let text = read(&dir.join(PACK_FILE)).ok()?;
        let root = DeTable::parse(&text).ok()?;
        let pack = root.get_ref().get("pack")?.get_ref().as_table()?;
        let text_of = |table: &DeTable, key: &str| {
            table
                .get(key)
                .and_then(|v| v.get_ref().as_str())
                .unwrap_or_default()
                .to_owned()
        };
        let scale = pack
            .get("scale")
            .and_then(|v| match v.get_ref() {
                DeValue::Integer(n) => integer(n),
                _ => None,
            })
            .map(|n| {
                n.clamp(
                    i64::from(*crate::settings::SCALE.start()),
                    i64::from(*crate::settings::SCALE.end()),
                ) as u16
            });
        let mut categories = BTreeMap::new();
        if let Some(table) = root
            .get_ref()
            .get("categories")
            .and_then(|v| v.get_ref().as_table())
        {
            for (k, v) in table.iter() {
                if let Some(cat) = v.get_ref().as_str() {
                    categories.insert(k.get_ref().as_ref().to_owned(), cat.to_owned());
                }
            }
        }
        Some(Self {
            name: text_of(pack, "name"),
            description: text_of(pack, "description"),
            style: text_of(pack, "style"),
            scale,
            categories,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub name: String,
    pub author: String,
    pub license: String,
    pub description: String,
    pub category: String,
    pub source: String,
    /// Whether this skin loads shared design tokens from `../tokens.toml`.
    pub tokens: bool,
    /// Whether its tokens file defines dark and light themes.
    pub themed: bool,
    /// Whether the light theme of its tokens was chosen.
    pub light: bool,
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
    pub look: Look,
    pub click: Option<Click>,
    /// Without one the meter is always drawn.
    pub show: Option<Expr>,
}

impl Meter {
    /// A condition whose data is missing hides the meter.
    pub fn shown(&self, data: &Data) -> bool {
        match &self.show {
            Some(show) => show.value(data).is_some_and(|v| v != 0.),
            None => true,
        }
    }
}

/// What a click on a meter does. A skin can only choose from this list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Click {
    Panel,
    Play,
    Next,
    Previous,
    /// An address that starts with `https://`.
    Web(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Fixed(Rgba),
    /// Follows the thresholds of a metric. The colour is for the normal level.
    Level(Metric, Rgba),
    Blend(Gradient),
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
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    pub source: Expr,
    pub min: f64,
    pub max: f64,
    /// Changes glide instead of jumping.
    pub smooth: bool,
}

/// What a needle looks like.
#[derive(Clone, Debug, PartialEq)]
pub enum Hand {
    Line {
        /// From the centre. Half of the smaller side if it is missing.
        length: Option<f32>,
        /// What goes past the centre to the other side.
        tail: f32,
        width: f32,
        color: Ink,
        /// The ends are round.
        round: bool,
    },
    Image {
        file: PathBuf,
        /// The pixel that goes on the centre. The middle one if it is missing.
        pivot: Option<[f32; 2]>,
        zoom: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Text {
        text: Template,
        font: Font,
        color: Ink,
        align: Align,
        /// Which part of the line sits at `at`'s y, or how it fits in `size`.
        valign: Align,
        wrap: bool,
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
    /// The photos of a folder of the skin, one after another.
    Slides {
        folder: PathBuf,
        /// Sorted by name. Without any, nothing is drawn.
        files: Vec<PathBuf>,
        /// Seconds that each one stays.
        every: u32,
        opacity: f32,
        fit: Fit,
    },
    /// Bars with the sound of this moment.
    Spectrum {
        bars: u16,
        gap: f32,
        color: Ink,
        radius: f32,
    },
    /// The image of the music that is playing.
    Cover { opacity: f32, fit: Fit },
    Ring {
        source: Gauge,
        width: f32,
        color: Ink,
        back: Option<Ink>,
        /// Degrees clockwise from the top.
        start: f32,
        /// Negative when it goes counterclockwise. Never 0.
        sweep: f32,
        /// The ends are round.
        round: bool,
    },
    Histogram {
        source: Metric,
        /// At least 2.
        bars: u16,
        gap: f32,
        color: Ink,
        radius: f32,
    },
    Needle {
        source: Gauge,
        /// The same as in a ring.
        start: f32,
        sweep: f32,
        hand: Hand,
    },
    /// The `shape` of the file.
    Outline {
        outline: Arc<Outline>,
        fill: Option<Ink>,
        stroke: Option<(Ink, f32)>,
    },
    /// The desktop background behind the widget, blurred: glass.
    Backdrop {
        radius: f32,
        /// How far the blur spreads, in logical pixels.
        frost: f32,
        /// 1 leaves the colours as they are.
        saturation: f32,
        /// How wide the edge that bends the background like a lens is, in
        /// logical pixels. 0 leaves flat glass.
        refract: f32,
    },
}

impl Skin {
    /// Metrics that have to be read while this skin is on screen.
    pub fn metrics(&self) -> impl Iterator<Item = Metric> + '_ {
        self.keys().filter_map(|key| match key {
            Key::Metric(metric) => Some(metric),
            _ => None,
        })
    }

    /// The same for the rest of the sources.
    pub fn sources(&self) -> Wanted {
        let mut wanted = Wanted::default();
        for key in self.keys() {
            if let Key::Live(key) = key {
                wanted.add(key.source());
            }
        }
        for meter in &self.meters {
            match meter.shape {
                Shape::Spectrum { .. } => wanted.add(Source::Audio),
                Shape::Cover { .. } => wanted.add(Source::Music),
                _ => {}
            }
        }
        wanted
    }

    fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        let ink = |ink: &Ink| match ink {
            Ink::Level(metric, _) => Some(Key::Metric(*metric)),
            Ink::Fixed(_) | Ink::Blend(_) => None,
        };
        self.meters.iter().flat_map(move |meter| {
            let mut list = Vec::new();
            let show = meter.show.iter().flat_map(Expr::keys);
            list.extend(show);
            match &meter.shape {
                Shape::Text { text, color, .. } => {
                    list.extend(text.keys());
                    list.extend(ink(color));
                }
                Shape::Box { fill, border, .. } => {
                    list.extend(fill.as_ref().and_then(ink));
                    list.extend(border.as_ref().and_then(|(color, _)| ink(color)));
                }
                Shape::Bar {
                    source,
                    color,
                    back,
                    ..
                }
                | Shape::Ring {
                    source,
                    color,
                    back,
                    ..
                } => {
                    list.extend(source.source.keys());
                    list.extend(ink(color));
                    list.extend(back.as_ref().and_then(ink));
                }
                Shape::Line {
                    source,
                    color,
                    fill,
                    ..
                } => {
                    list.push(Key::Metric(*source));
                    list.extend(ink(color));
                    list.extend(fill.as_ref().and_then(ink));
                }
                Shape::Image { .. }
                | Shape::Slides { .. }
                | Shape::Cover { .. }
                | Shape::Backdrop { .. } => {}
                Shape::Spectrum { color, .. } => list.extend(ink(color)),
                Shape::Histogram { source, color, .. } => {
                    list.push(Key::Metric(*source));
                    list.extend(ink(color));
                }
                Shape::Needle { source, hand, .. } => {
                    list.extend(source.source.keys());
                    if let Hand::Line { color, .. } = hand {
                        list.extend(ink(color));
                    }
                }
                Shape::Outline { fill, stroke, .. } => {
                    list.extend(fill.as_ref().and_then(ink));
                    list.extend(stroke.as_ref().and_then(|(color, _)| ink(color)));
                }
            }
            list
        })
    }

    /// Whether it shows the desktop background behind it.
    pub fn glass(&self) -> bool {
        let backdrop = |m: &Meter| matches!(m.shape, Shape::Backdrop { .. });
        self.meters.iter().any(backdrop)
    }

    /// Files that change how the skin looks.
    pub fn files(&self, dir: &Path) -> Vec<PathBuf> {
        let images = self.meters.iter().filter_map(|m| match &m.shape {
            Shape::Image { file, .. }
            | Shape::Needle {
                hand: Hand::Image { file, .. },
                ..
            } => Some(file.clone()),
            // Its date changes when photos are added or removed.
            Shape::Slides { folder, .. } => Some(folder.clone()),
            _ => None,
        });
        let tokens = self
            .tokens
            .then(|| dir.parent().map(|parent| parent.join(TOKENS_FILE)))
            .flatten();
        [dir.join(FILE), dir.join("fonts")]
            .into_iter()
            .chain(tokens)
            .chain(images)
            .chain(self.fonts.iter().cloned())
            .collect()
    }

    /// Reads the skin in `dir`. `vars` replaces values by name; the names that
    /// the skin does not have are ignored. The error names the file and line.
    pub fn load(dir: &Path, vars: &BTreeMap<String, String>) -> Result<Self, String> {
        let text = read(&dir.join(FILE)).map_err(|why| format!("{FILE}: {why}"))?;
        parse(dir, &text, vars)
    }
}

/// "#rgb", "#rgba", "#rrggbb", "#rrggbbaa" or "transparent".
pub fn color(text: &str) -> Option<Rgba> {
    if text == "transparent" {
        return Some(Rgba([0; 4]));
    }
    let digits = text
        .strip_prefix('#')?
        .chars()
        .map(|c| Some(c.to_digit(16)? as u8))
        .collect::<Option<Vec<_>>>()?;
    let byte = |pair: [u8; 2]| pair[0] * 16 + pair[1];
    Some(Rgba(match digits[..] {
        [r, g, b] => [r * 17, g * 17, b * 17, 255],
        [r, g, b, a] => [r, g, b, a].map(|v| v * 17),
        [r, s, g, h, b, c] => [byte([r, s]), byte([g, h]), byte([b, c]), 255],
        [r, s, g, h, b, c, a, d] => [[r, s], [g, h], [b, c], [a, d]].map(byte),
        _ => return None,
    }))
}

// Files

fn read(path: &Path) -> Result<String, String> {
    let unreadable = |e: io::Error| match e.kind() {
        io::ErrorKind::NotFound => "el archivo no existe".into(),
        _ => format!("no se puede leer: {e}"),
    };
    let file = crate::files::open(path).map_err(unreadable)?;
    let mut data = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(unreadable)?;
    if data.len() as u64 > LIMIT {
        return Err("el archivo supera los 256 KB".into());
    }
    String::from_utf8(data).map_err(|_| "el archivo no es UTF-8".into())
}

fn has_extension(path: &Path, list: &[&str]) -> bool {
    path.extension()
        .is_some_and(|e| list.iter().any(|known| e.eq_ignore_ascii_case(known)))
}

/// Refuses names that would leave the folder of the skin.
fn stays_inside(name: &str) -> Result<(), String> {
    let inside = !name.is_empty()
        && !name.contains([':', '\\'])
        // Windows may drop the dots and spaces at the end of a name, which
        // would turn it into another one.
        && name.split('/').all(|part| !part.ends_with(['.', ' ']))
        && Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if inside {
        Ok(())
    } else {
        Err(format!(
            "la ruta `{name}` tiene que quedar dentro de la carpeta de la skin y separar con `/`"
        ))
    }
}

/// Finds an image of the skin without leaving its folder.
fn image_file(dir: &Path, name: &str) -> Result<PathBuf, String> {
    stays_inside(name)?;
    let relative = Path::new(name);
    if !has_extension(relative, &["png", "jpg", "jpeg"]) {
        return Err(format!("`{name}` no es PNG ni JPG"));
    }
    let mut path = dir.to_path_buf();
    let mut regular = false;
    for part in relative.components() {
        path.push(part);
        let info = fs::symlink_metadata(&path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => format!("el archivo `{name}` no existe"),
            _ => format!("no se puede leer `{name}`: {e}"),
        })?;
        if linked(&info) {
            return Err(format!("`{name}` pasa por un enlace"));
        }
        regular = info.is_file();
        if regular && info.len() > ASSET_LIMIT {
            return Err(format!("`{name}` supera los 8 MB"));
        }
    }
    if !regular {
        return Err(format!("`{name}` no es un archivo"));
    }
    Ok(dir.join(relative))
}

/// Lists the photos of a folder of the skin, sorted by name. The user fills
/// it, so other files, links and photos over 8 MB are skipped instead of
/// breaking the skin.
fn image_folder(dir: &Path, name: &str) -> Result<(PathBuf, Vec<PathBuf>), String> {
    stays_inside(name)?;
    let mut folder = dir.to_path_buf();
    for part in Path::new(name).components() {
        folder.push(part);
        let info = fs::symlink_metadata(&folder).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => format!("la carpeta `{name}` no existe"),
            _ => format!("no se puede leer `{name}`: {e}"),
        })?;
        if linked(&info) {
            return Err(format!("`{name}` pasa por un enlace"));
        }
        if !info.is_dir() {
            return Err(format!("`{name}` no es una carpeta"));
        }
    }
    let unreadable = |e: io::Error| format!("no se puede leer la carpeta `{name}`: {e}");
    let mut files = Vec::new();
    for entry in fs::read_dir(&folder).map_err(unreadable)? {
        let file = entry.map_err(unreadable)?.path();
        if !has_extension(&file, &["png", "jpg", "jpeg"]) {
            continue;
        }
        let photo = fs::symlink_metadata(&file)
            .is_ok_and(|info| !linked(&info) && info.is_file() && info.len() <= ASSET_LIMIT);
        if photo {
            files.push(file);
        }
    }
    files.sort();
    files.truncate(MAX_SLIDES);
    Ok((folder, files))
}

fn font_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = dir.join("fonts");
    let unreadable = |e: io::Error| format!("no se puede leer la carpeta `fonts`: {e}");
    match fs::symlink_metadata(&dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(unreadable(e)),
        Ok(info) if linked(&info) || !info.is_dir() => {
            return Err("`fonts` tiene que ser una carpeta, no un archivo ni un enlace".into());
        }
        Ok(_) => {}
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).map_err(unreadable)? {
        let path = entry.map_err(unreadable)?.path();
        if !has_extension(&path, &["ttf", "otf", "ttc"]) {
            continue;
        }
        let info = fs::symlink_metadata(&path).map_err(unreadable)?;
        if linked(&info) || !info.is_file() {
            continue;
        }
        if info.len() > ASSET_LIMIT {
            let name = path.file_name().unwrap_or_default().display();
            return Err(format!("la fuente `{name}` supera los 8 MB"));
        }
        if files.len() == MAX_FONTS {
            return Err(format!(
                "la carpeta `fonts` supera los {MAX_FONTS} archivos"
            ));
        }
        files.push(path);
    }
    files.sort();
    Ok(files)
}

// Errors

/// What is wrong and where.
struct Fault {
    /// Byte offset in the file.
    at: Option<usize>,
    why: String,
}

type Checked<T> = Result<T, Fault>;

fn fault(at: usize, why: impl Into<String>) -> Fault {
    Fault {
        at: Some(at),
        why: why.into(),
    }
}

// Variables

enum Piece<'a> {
    Text(&'a str),
    Name(&'a str),
}

fn in_name(c: char) -> bool {
    matches!(c, 'a'..='z' | '0'..='9' | '_')
}

/// Splits a text at its `$name` references. `$$` is the text `$`.
fn pieces(text: &str) -> impl Iterator<Item = Piece<'_>> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let piece;
        (piece, rest) = if let Some(after) = rest.strip_prefix("$$") {
            (Piece::Text("$"), after)
        } else if let Some(after) = rest.strip_prefix('$') {
            let end = after.find(|c| !in_name(c)).unwrap_or(after.len());
            let (name, after) = after.split_at(end);
            (Piece::Name(name), after)
        } else {
            let (plain, after) = rest.split_at(rest.find('$').unwrap_or(rest.len()));
            (Piece::Text(plain), after)
        };
        Some(piece)
    })
}

fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(in_name)
}

/// Whether Windows applications are currently using light mode.
pub fn system_light_theme() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .is_ok_and(|v| v != 0)
}

/// Reads shared pack design tokens from `../tokens.toml` and selects the theme.
/// Also says whether it defines both themes and whether the light one was chosen.
fn load_tokens(dir: &Path, mode: &str) -> Result<(BTreeMap<String, String>, bool, bool), String> {
    let Some(parent) = dir.parent() else {
        return Err(format!("{TOKENS_FILE}: falta la carpeta del pack"));
    };
    let text = read(&parent.join(TOKENS_FILE)).map_err(|why| format!("{TOKENS_FILE}: {why}"))?;
    let root = DeTable::parse(&text)
        .map_err(|e| format!("{TOKENS_FILE}: TOML inválido: {}", e.message()))?;
    let table = root.get_ref();
    let mut out = BTreeMap::new();
    let mut insert_table = |section: &DeTable, label: &str| -> Result<(), String> {
        for (key, value) in section.iter() {
            let name = key.get_ref().as_ref();
            if !valid_name(name) {
                return Err(format!(
                    "{TOKENS_FILE}: nombre de token inválido `{name}` en `{label}`"
                ));
            }
            let field = Field {
                key: name,
                value,
                vars: None,
                tokens: None,
            };
            let literal = field
                .literal()
                .map_err(|f| format!("{TOKENS_FILE}: {}", f.why))?;
            out.insert(name.to_owned(), literal);
            if out.len() > MAX_TOKENS {
                return Err(format!("{TOKENS_FILE}: supera los {MAX_TOKENS} tokens"));
            }
        }
        Ok(())
    };
    if let Some(tokens) = table.get("tokens") {
        let tokens = tokens
            .get_ref()
            .as_table()
            .ok_or_else(|| format!("{TOKENS_FILE}: `[tokens]` tiene que ser una tabla"))?;
        insert_table(tokens, "tokens")?;
    }
    let (mut themed, mut light) = (false, false);
    if let Some(themes) = table.get("themes") {
        let themes = themes
            .get_ref()
            .as_table()
            .ok_or_else(|| format!("{TOKENS_FILE}: `[themes]` tiene que ser una tabla"))?;
        let chosen = match mode {
            "" | "auto" => {
                if system_light_theme() {
                    "light"
                } else {
                    "dark"
                }
            }
            "dark" => "dark",
            "light" => "light",
            other => {
                return Err(format!(
                    "valor inválido en la variable `theme`: `{other}`; opciones: `auto`, `dark`, `light`"
                ));
            }
        };
        themed = themes.get("dark").is_some() && themes.get("light").is_some();
        let selected = themes
            .get(chosen)
            .and_then(|v| v.get_ref().as_table())
            .ok_or_else(|| format!("{TOKENS_FILE}: falta la tabla `[themes.{chosen}]`"))?;
        insert_table(selected, &format!("themes.{chosen}"))?;
        light = chosen == "light";
    }
    Ok((out, themed, light))
}

fn variables(table: Field, replaced: &BTreeMap<String, String>) -> Checked<Vec<Var>> {
    let mut entries: Vec<_> = table.table("`[vars]`")?.table.iter().collect();
    // The table is sorted by name.
    entries.sort_by_key(|(key, _)| key.span().start);
    if let Some((key, _)) = entries.get(MAX_VARS) {
        let why = format!("la skin supera las {MAX_VARS} variables");
        return Err(fault(key.span().start, why));
    }
    entries
        .into_iter()
        .map(|(key, value)| {
            let name = key.get_ref().as_ref();
            if !valid_name(name) {
                let why = format!(
                    "nombre de variable inválido `{name}`: lleva minúsculas, números y `_`, y empieza con una letra"
                );
                return Err(fault(key.span().start, why));
            }
            let field = Field {
                key: name,
                value,
                vars: None,
                tokens: None,
            };
            let (default, label) = if value.get_ref().is_table() {
                let mut fields = field.table(&format!("la variable `{name}`"))?;
                let default = fields.required("value")?.literal()?;
                let label = fields.text_or("label", name)?;
                fields.finish()?;
                (default, label)
            } else {
                (field.literal()?, name.into())
            };
            Ok(Var {
                name: name.into(),
                label,
                value: replaced.get(name).unwrap_or(&default).clone(),
                default,
            })
        })
        .collect()
}

/// Puts the pack tokens that variables name, as `$blue`, in their place: a
/// colour that the user may change can then follow the theme until changed.
/// Only tokens: a variable never takes another variable.
fn with_tokens(vars: &mut [Var], tokens: &BTreeMap<String, String>) -> Result<(), String> {
    for var in vars {
        for text in [&mut var.default, &mut var.value] {
            let mut out = String::new();
            for piece in pieces(text) {
                match piece {
                    Piece::Text(plain) => out.push_str(plain),
                    Piece::Name(name) => match tokens.get(name) {
                        Some(token) => out.push_str(token),
                        None => {
                            return Err(format!(
                                "la variable `{}` usa `${name}`, que no es un token del pack",
                                var.name
                            ));
                        }
                    },
                }
            }
            *text = out;
        }
    }
    Ok(())
}

// Fields

fn integer(number: &DeInteger) -> Option<i64> {
    i64::from_str_radix(number.as_str(), number.radix()).ok()
}

/// A value of the file, which may use variables and pack tokens.
#[derive(Clone, Copy)]
struct Field<'a> {
    key: &'a str,
    value: &'a Spanned<DeValue<'a>>,
    /// `None` outside of `[[meter]]`, where texts are literal.
    vars: Option<&'a [Var]>,
    /// Shared design tokens of the pack, if the skin opted in.
    tokens: Option<&'a BTreeMap<String, String>>,
}

impl<'a> Field<'a> {
    fn at(&self) -> usize {
        self.value.span().start
    }

    /// The variable to blame when the value is wrong. One changed by the user
    /// is more suspicious than those of the skin.
    fn var(&self) -> Option<&'a Var> {
        let vars = self.vars?;
        let used: Vec<_> = pieces(self.value.get_ref().as_str()?)
            .filter_map(|piece| match piece {
                Piece::Text(_) => None,
                Piece::Name(name) => vars.iter().find(|v| v.name == name),
            })
            .collect();
        let changed = used.iter().find(|v| v.value != v.default);
        changed.or(used.first()).copied()
    }

    fn fault(&self, why: impl Into<String>) -> Fault {
        let why = why.into();
        let why = match self.var() {
            Some(var) => format!("valor inválido en la variable `{}`: {why}", var.name),
            None => why,
        };
        fault(self.at(), why)
    }

    fn table(&self, place: &str) -> Checked<Fields<'a>> {
        let table = self.value.get_ref().as_table();
        Ok(Fields {
            table: table.ok_or_else(|| self.fault(format!("{place} tiene que ser una tabla")))?,
            place: place.into(),
            at: self.at(),
            vars: self.vars,
            tokens: self.tokens,
            asked: Vec::new(),
        })
    }

    /// The text with its variables replaced, up to `most` characters. `convert`
    /// changes their values, not the rest of the text.
    fn expand(&self, most: usize, convert: impl Fn(&str) -> String) -> Checked<String> {
        let Some(raw) = self.value.get_ref().as_str() else {
            return Err(self.fault(format!("`{}` tiene que ser un texto", self.key)));
        };
        let Some(vars) = self.vars else {
            return Ok(raw.into());
        };
        let mut text = String::new();
        let mut length = 0;
        for piece in pieces(raw) {
            let (plain, replaced) = match piece {
                Piece::Text(plain) => (plain, false),
                Piece::Name("") => {
                    let why = "falta el nombre de la variable después de `$` (`$$` escribe un `$`)";
                    return Err(fault(self.at(), why));
                }
                Piece::Name(name) => match vars.iter().find(|v| v.name == name) {
                    Some(var) => (var.value.as_str(), true),
                    None => match self.tokens.and_then(|tokens| tokens.get(name)) {
                        Some(token) => (token.as_str(), true),
                        None => {
                            let why = format!("la variable `${name}` no existe");
                            return Err(fault(self.at(), why));
                        }
                    },
                },
            };
            // Checked at each step: a long variable used many times would
            // take gigabytes.
            length += plain.chars().count();
            if length > most {
                let why = format!("`{}` supera los {most} caracteres", self.key);
                return Err(self.fault(why));
            }
            if replaced {
                text.push_str(&convert(plain));
            } else {
                text.push_str(plain);
            }
        }
        Ok(text)
    }

    fn text(&self) -> Checked<String> {
        self.expand(MAX_TEXT, str::to_owned)
    }

    fn template(&self) -> Checked<Template> {
        // What the user writes in a variable is not part of the template.
        let text = self.expand(MAX_TEXT, |value| {
            value.replace('{', "{{").replace('}', "}}")
        })?;
        Template::parse(&text).map_err(|why| self.fault(why))
    }

    fn outline(&self) -> Checked<Outline> {
        let text = self.expand(outline::MAX_TEXT, str::to_owned)?;
        Outline::parse(&text).map_err(|why| self.fault(why))
    }

    /// The default of a variable: numbers are kept as they are written.
    fn literal(&self) -> Checked<String> {
        match self.value.get_ref() {
            DeValue::String(text) => Some(text.to_string()),
            DeValue::Integer(number) => integer(number).map(|n| n.to_string()),
            DeValue::Float(number) => Some(number.as_str())
                .filter(|n| n.parse().is_ok_and(f64::is_finite))
                .map(|n| n.trim_start_matches('+').into()),
            _ => None,
        }
        .ok_or_else(|| self.fault(format!("`{}` tiene que ser un texto o un número", self.key)))
    }

    fn number(&self) -> Checked<f64> {
        match self.value.get_ref() {
            DeValue::Integer(number) => integer(number).map(|n| n as f64),
            DeValue::Float(number) => number.as_str().parse().ok(),
            DeValue::String(_) if self.vars.is_some() => self.text()?.parse().ok(),
            _ => None,
        }
        .filter(|n| n.is_finite())
        .ok_or_else(|| self.fault(format!("`{}` tiene que ser un número", self.key)))
    }

    fn within(&self, (low, high): (f64, f64)) -> Checked<f32> {
        let number = self.number()?;
        if !(low..=high).contains(&number) {
            let why = format!("`{}` tiene que estar entre {low} y {high}", self.key);
            return Err(self.fault(why));
        }
        Ok(number as f32)
    }

    fn pair(&self, limits: (f64, f64)) -> Checked<[f32; 2]> {
        let Some([first, second]) = self.value.get_ref().as_array().map(|a| &a[..]) else {
            let why = format!("`{}` tiene que ser una lista de dos números", self.key);
            return Err(self.fault(why));
        };
        let item = |value| Field { value, ..*self }.within(limits);
        Ok([item(first)?, item(second)?])
    }

    fn ink(&self) -> Checked<Ink> {
        let text = self.text()?;
        let fixed = |text: &str| self.color_in(text);
        if let Some(colors) = text.strip_prefix("radial ") {
            return Ok(Ink::Blend(self.gradient(None, colors)?));
        }
        if let Some(rest) = text.strip_prefix("linear ") {
            let (angle, colors) = rest.trim().split_once(' ').unwrap_or((rest, ""));
            let angle = angle.parse().ok().filter(|a: &f32| a.abs() <= 360.);
            let why =
                || self.fault("`linear` necesita un ángulo de -360 a 360 antes de los colores");
            return Ok(Ink::Blend(
                self.gradient(Some(angle.ok_or_else(why)?), colors)?,
            ));
        }
        let Some(level) = text.strip_prefix("level:") else {
            return Ok(Ink::Fixed(fixed(&text)?));
        };
        let (name, normal) = match level.split_once(' ') {
            Some((name, normal)) => (name, fixed(normal.trim())?),
            None => (level, Rgba([255; 4])),
        };
        match Key::parse(name) {
            Some(Key::Metric(metric)) => Ok(Ink::Level(metric, normal)),
            _ => Err(self.fault(format!("métrica desconocida `{name}`"))),
        }
    }

    fn color_in(&self, text: &str) -> Checked<Rgba> {
        color(text).ok_or_else(|| self.fault(format!("color inválido `{text}`")))
    }

    fn color(&self) -> Checked<Rgba> {
        self.color_in(&self.text()?)
    }

    /// "#f00 #0f0 30% #00f": colours, some of them with their position.
    fn gradient(&self, angle: Option<f32>, text: &str) -> Checked<Gradient> {
        let mut stops: Vec<(Option<f32>, Rgba)> = Vec::new();
        for word in text.split_whitespace() {
            match (word.strip_suffix('%'), stops.last_mut()) {
                (Some(number), Some((place @ None, _))) => {
                    let number = number.parse::<f32>().ok();
                    let number = number.filter(|n| (0. ..=100.).contains(n));
                    let why = || self.fault(format!("posición inválida `{word}` en el degradado"));
                    *place = Some(number.ok_or_else(why)? / 100.);
                }
                _ => stops.push((None, self.color_in(word)?)),
            }
        }
        let count = stops.len();
        if !(2..=MAX_STOPS).contains(&count) {
            let why = format!("un degradado lleva de 2 a {MAX_STOPS} colores");
            return Err(self.fault(why));
        }
        let mut list = [None; MAX_STOPS];
        for (i, (place, color)) in stops.into_iter().enumerate() {
            let even = i as f32 / (count - 1) as f32;
            list[i] = Some((place.unwrap_or(even), color));
        }
        if !list.iter().flatten().is_sorted_by_key(|(place, _)| *place) {
            return Err(self.fault("las posiciones del degradado tienen que ir de menor a mayor"));
        }
        Ok(Gradient { angle, stops: list })
    }

    /// `[x, y, ancho, alto]`
    fn area(&self) -> Checked<Area> {
        let Some([x, y, w, h]) = self.value.get_ref().as_array().map(|a| &a[..]) else {
            let why = format!("`{}` tiene que ser una lista de cuatro números", self.key);
            return Err(self.fault(why));
        };
        let item = |value, low| Field { value, ..*self }.within((low, 10000.));
        Ok(Area {
            x: item(x, -10000.)?,
            y: item(y, -10000.)?,
            w: item(w, 0.)?,
            h: item(h, 0.)?,
        })
    }

    fn click(&self) -> Checked<Click> {
        let text = self.text()?;
        Ok(match text.as_str() {
            "panel" => Click::Panel,
            "play" => Click::Play,
            "next" => Click::Next,
            "previous" => Click::Previous,
            web if web.starts_with("https://")
                && web.len() > 8
                && !web.contains(|c: char| c.is_whitespace() || c.is_control()) =>
            {
                Click::Web(text)
            }
            _ => {
                let why = format!(
                    "`click` no admite `{text}`; opciones: `panel`, `play`, `next`, `previous` o \
                     una dirección `https://`"
                );
                return Err(self.fault(why));
            }
        })
    }

    /// `text` is the one of this field, or a part of it.
    fn calculation(&self, text: &str) -> Checked<Expr> {
        Expr::parse(text).map_err(|why| self.fault(why))
    }

    /// The name of a datum or, after a `=`, a calculation. Only the former
    /// returns its key, even if the calculation is nothing else than a datum.
    fn source(&self) -> Checked<(Expr, Option<Key>)> {
        let text = self.text()?;
        if let Some(calculation) = text.strip_prefix('=') {
            return Ok((self.calculation(calculation)?, None));
        }
        let key = Key::numeric(&text).map_err(|why| self.fault(why))?;
        let expr = Expr::from(key);
        let key = expr.key();
        Ok((expr, key))
    }
}

/// Reads a table and remembers what was asked, so that the rest is an error.
struct Fields<'a> {
    table: &'a DeTable<'a>,
    /// How errors call this table.
    place: String,
    /// Byte offset of its beginning.
    at: usize,
    vars: Option<&'a [Var]>,
    tokens: Option<&'a BTreeMap<String, String>>,
    asked: Vec<&'static str>,
}

impl<'a> Fields<'a> {
    fn get(&mut self, key: &'static str) -> Option<Field<'a>> {
        self.asked.push(key);
        Some(Field {
            key,
            value: self.table.get(key)?,
            vars: self.vars,
            tokens: self.tokens,
        })
    }

    fn required(&mut self, key: &'static str) -> Checked<Field<'a>> {
        self.get(key)
            .ok_or_else(|| fault(self.at, format!("falta `{key}` en {}", self.place)))
    }

    fn text_or(&mut self, key: &'static str, missing: &str) -> Checked<String> {
        self.get(key).map_or(Ok(missing.into()), |f| f.text())
    }

    fn number_or(&mut self, key: &'static str, limits: (f64, f64), missing: f32) -> Checked<f32> {
        self.get(key).map_or(Ok(missing), |f| f.within(limits))
    }

    /// A number without decimals.
    fn whole_or(&mut self, key: &'static str, limits: (f64, f64), missing: u16) -> Checked<u16> {
        let Some(field) = self.get(key) else {
            return Ok(missing);
        };
        let number = field.within(limits)?;
        if number.fract() != 0. {
            return Err(field.fault(format!("`{key}` tiene que ser un número entero")));
        }
        Ok(number as u16)
    }

    /// False when it is missing.
    fn flag(&mut self, key: &'static str) -> Checked<bool> {
        self.get(key).map_or(Ok(false), |f| {
            let why = || f.fault(format!("`{key}` tiene que ser `true` o `false`"));
            f.value.get_ref().as_bool().ok_or_else(why)
        })
    }

    fn ink(&mut self, key: &'static str) -> Checked<Option<Ink>> {
        self.get(key).map(|f| f.ink()).transpose()
    }

    fn ink_or_white(&mut self, key: &'static str) -> Checked<Ink> {
        Ok(self.ink(key)?.unwrap_or(Ink::Fixed(Rgba([255; 4]))))
    }

    /// One of a list of words.
    fn choice<T: Copy + Default>(
        &mut self,
        key: &'static str,
        options: &[(&str, T)],
    ) -> Checked<T> {
        let Some(field) = self.get(key) else {
            return Ok(T::default());
        };
        let text = field.text()?;
        match options.iter().find(|(name, _)| *name == text) {
            Some((_, value)) => Ok(*value),
            None => {
                let names: Vec<_> = options.iter().map(|(n, _)| format!("`{n}`")).collect();
                let names = names.join(", ");
                Err(field.fault(format!("`{key}` no admite `{text}`; opciones: {names}")))
            }
        }
    }

    /// Fails if there are keys that nobody asked for.
    fn finish(self) -> Checked<()> {
        let unknown = self
            .table
            .keys()
            .filter(|key| !self.asked.contains(&key.get_ref().as_ref()))
            .min_by_key(|key| key.span().start);
        match unknown {
            Some(key) => {
                let why = format!("clave desconocida `{}` en {}", key.get_ref(), self.place);
                Err(fault(key.span().start, why))
            }
            None => Ok(()),
        }
    }
}

// Document

fn parse(dir: &Path, text: &str, vars: &BTreeMap<String, String>) -> Result<Skin, String> {
    document(dir, text, vars).map_err(|Fault { at, why }| match at {
        Some(at) => {
            let line = 1 + text.bytes().take(at).filter(|b| *b == b'\n').count();
            format!("{FILE}:{line}: {why}")
        }
        None => format!("{FILE}: {why}"),
    })
}

fn document(dir: &Path, text: &str, replaced: &BTreeMap<String, String>) -> Checked<Skin> {
    let root = DeTable::parse(text).map_err(|e| Fault {
        at: e.span().map(|span| span.start),
        why: format!("TOML inválido: {}", e.message()),
    })?;
    let mut root = Fields {
        table: root.get_ref(),
        place: "la raíz".into(),
        at: 0,
        vars: None,
        tokens: None,
        asked: Vec::new(),
    };

    let head = root.get("skin").ok_or_else(|| Fault {
        at: None,
        why: "falta la tabla `[skin]`".into(),
    })?;
    let mut head = head.table("`[skin]`")?;
    // Before anything else: another format may have other keys.
    let field = head.required("format")?;
    let format = field.number()?;
    if format != 1. {
        let why = format!("el formato {format} no es compatible con esta versión");
        return Err(field.fault(why));
    }
    let name = head.required("name")?.text()?;
    let size = head.required("size")?.pair((8., 4096.))?;
    let author = head.text_or("author", "")?;
    let license = head.text_or("license", "")?;
    let description = head.text_or("description", "")?;
    let category = head.text_or("category", "")?;
    let source = head.text_or("source", "")?;
    let use_tokens = head.flag("tokens")?;
    head.finish()?;

    let mut vars = match root.get("vars") {
        Some(table) => variables(table, replaced)?,
        None => Vec::new(),
    };
    let (tokens, themed, light) = if use_tokens {
        let mode = vars
            .iter()
            .find(|v| v.name == "theme")
            .map(|v| v.value.as_str())
            .or_else(|| replaced.get("theme").map(String::as_str))
            .unwrap_or("auto");
        let (map, themed, light) = load_tokens(dir, mode).map_err(|why| Fault { at: None, why })?;
        with_tokens(&mut vars, &map).map_err(|why| Fault { at: None, why })?;
        (Some(map), themed, light)
    } else {
        (None, false, false)
    };
    let meters = match root.get("meter") {
        Some(list) => meters(dir, list, &vars, tokens.as_ref())?,
        None => Vec::new(),
    };
    root.finish()?;
    Ok(Skin {
        name,
        author,
        license,
        description,
        category,
        source,
        tokens: use_tokens,
        themed,
        light,
        size,
        vars,
        meters,
        fonts: font_files(dir).map_err(|why| Fault { at: None, why })?,
    })
}

// Meters

fn meters(
    dir: &Path,
    list: Field,
    vars: &[Var],
    tokens: Option<&BTreeMap<String, String>>,
) -> Checked<Vec<Meter>> {
    let Some(items) = list.value.get_ref().as_array() else {
        return Err(list.fault("los elementos se escriben con `[[meter]]`"));
    };
    if let Some(extra) = items.get(MAX_METERS) {
        let why = format!("la skin supera los {MAX_METERS} elementos");
        return Err(fault(extra.span().start, why));
    }
    items
        .iter()
        .map(|value| {
            let item = Field {
                key: "meter",
                value,
                vars: Some(vars),
                tokens,
            };
            meter(dir, item.table("`[[meter]]`")?)
        })
        .collect()
}

fn meter(dir: &Path, mut fields: Fields) -> Checked<Meter> {
    let field = fields.required("type")?;
    let kind = field.text()?;
    fields.place = format!("`{kind}`");
    let (shape, sized) = match kind.as_str() {
        "text" => (text(&mut fields)?, false),
        "box" => (rectangle(&mut fields)?, true),
        "bar" => (bar(&mut fields)?, true),
        "line" => (line(&mut fields)?, true),
        "image" => (image(dir, &mut fields)?, false),
        "cover" => (cover(&mut fields)?, true),
        "spectrum" => (spectrum(&mut fields)?, true),
        "ring" => (ring(&mut fields)?, true),
        "histogram" => (histogram(&mut fields)?, true),
        "needle" => (needle(dir, &mut fields)?, true),
        "shape" => (outline(&mut fields)?, false),
        "backdrop" => (backdrop(&mut fields)?, true),
        _ => return Err(field.fault(format!("tipo desconocido `{kind}`"))),
    };
    let [x, y] = match fields.get("at") {
        Some(at) => at.pair((-10000., 10000.))?,
        None => [0.; 2],
    };
    let size = if sized {
        Some(fields.required("size")?)
    } else {
        fields.get("size")
    };
    let [w, h] = match &size {
        Some(size) => size.pair((0., 10000.))?,
        None => [0.; 2],
    };
    let look = look(&mut fields)?;
    let click = match fields.get("click") {
        Some(field) if size.is_none() => {
            return Err(field.fault("`click` necesita `size`"));
        }
        Some(field) => Some(field.click()?),
        None => None,
    };
    let show = match fields.get("show") {
        Some(field) => Some(field.calculation(&field.text()?)?),
        None => None,
    };
    fields.finish()?;
    Ok(Meter {
        area: Area { x, y, w, h },
        shape,
        look,
        click,
        show,
    })
}

/// What any meter admits. Every blur costs more the larger it is.
fn look(fields: &mut Fields) -> Checked<Look> {
    const BLUR: (f64, f64) = (0., 60.);
    let outline = fields.get("outline").map(|f| f.color()).transpose()?;
    let width = fields.number_or("outline_width", (1., 8.), 1.)?;
    let shadow = fields.get("shadow").map(|f| f.color()).transpose()?;
    let blur = fields.number_or("shadow_blur", BLUR, 4.)?;
    let offset = match fields.get("shadow_at") {
        Some(field) => field.pair((-100., 100.))?,
        None => [0., 1.],
    };
    let radius = fields.number_or("clip_radius", LENGTH, 0.)?;
    Ok(Look {
        clip: match fields.get("clip") {
            Some(field) => Some((field.area()?, radius)),
            None => None,
        },
        blur: fields.number_or("blur", BLUR, 0.)?,
        outline: outline.map(|color| (color, width)),
        shadow: shadow.map(|color| Shadow {
            color,
            blur,
            offset,
        }),
    })
}

fn text(fields: &mut Fields) -> Checked<Shape> {
    let weight = fields.whole_or("weight", (100., 900.), 400)?;
    let italic = fields.flag("italic")?;
    let wrap = fields.flag("wrap")?;
    Ok(Shape::Text {
        text: fields.required("text")?.template()?,
        font: Font {
            family: fields.text_or("font", "Geist Mono")?,
            size: fields.number_or("font_size", (4., 500.), 13.)?,
            weight,
            italic,
        },
        color: fields.ink_or_white("color")?,
        align: fields.choice(
            "align",
            &[
                ("left", Align::Start),
                ("center", Align::Center),
                ("right", Align::End),
            ],
        )?,
        valign: fields.choice(
            "valign",
            &[
                ("top", Align::Start),
                ("center", Align::Center),
                ("bottom", Align::End),
            ],
        )?,
        wrap,
    })
}

fn rectangle(fields: &mut Fields) -> Checked<Shape> {
    let fill = fields.ink("fill")?;
    let border = fields.ink("border")?;
    if fill.is_none() && border.is_none() {
        return Err(fault(fields.at, "falta `fill` o `border` en `box`"));
    }
    let width = fields.number_or("border_width", LENGTH, 1.)?;
    Ok(Shape::Box {
        fill,
        radius: fields.number_or("radius", LENGTH, 0.)?,
        border: border.map(|ink| (ink, width)),
    })
}

fn bar(fields: &mut Fields) -> Checked<Shape> {
    Ok(Shape::Bar {
        source: gauge(fields)?,
        color: fields.ink_or_white("color")?,
        back: fields.ink("back")?,
        radius: fields.number_or("radius", LENGTH, 0.)?,
        direction: fields.choice(
            "direction",
            &[
                ("right", Direction::Right),
                ("left", Direction::Left),
                ("up", Direction::Up),
                ("down", Direction::Down),
            ],
        )?,
    })
}

fn gauge(fields: &mut Fields) -> Checked<Gauge> {
    let source = fields.required("source")?;
    let (expr, key) = source.source()?;
    let range = key.and_then(Key::range);
    let (low, high) = (fields.get("min"), fields.get("max"));
    let min = match low {
        Some(field) => field.number()?,
        None => range.map_or(0., |(min, _)| min),
    };
    let max = match (high, range) {
        (Some(field), _) => field.number()?,
        (None, Some((_, max))) => max,
        (None, None) => {
            let name = source.text()?;
            let why = format!("falta `max`: `{name}` no tiene una escala natural");
            return Err(Fault {
                at: Some(fields.at),
                ..source.fault(why)
            });
        }
    };
    if min >= max {
        // If only one of them comes from a variable, that is the one to name.
        let culprit = [high, low]
            .into_iter()
            .flatten()
            .max_by_key(|field| field.var().is_some());
        let why = "`min` tiene que ser menor que `max`";
        return Err(culprit.unwrap_or(source).fault(why));
    }
    Ok(Gauge {
        source: expr,
        min,
        max,
        smooth: fields.flag("smooth")?,
    })
}

/// A source that has history.
fn metric(fields: &mut Fields) -> Checked<Metric> {
    let source = fields.required("source")?;
    match source.source()? {
        (_, Some(Key::Metric(metric))) => Ok(metric),
        _ => Err(source.fault("`source` tiene que ser una métrica")),
    }
}

fn line(fields: &mut Fields) -> Checked<Shape> {
    Ok(Shape::Line {
        source: metric(fields)?,
        color: fields.ink_or_white("color")?,
        width: fields.number_or("width", LENGTH, 1.5)?,
        fill: fields.ink("fill")?,
    })
}

fn image(dir: &Path, fields: &mut Fields) -> Checked<Shape> {
    let (file, folder, every) = (
        fields.get("file"),
        fields.get("folder"),
        fields.get("every"),
    );
    let opacity = fields.number_or("opacity", (0., 1.), 1.)?;
    let fit = fit(fields, Fit::Contain)?;
    match (file, folder) {
        (Some(file), None) => {
            if let Some(every) = every {
                return Err(every.fault("`every` necesita `folder`"));
            }
            Ok(Shape::Image {
                file: image_file(dir, &file.text()?).map_err(|why| file.fault(why))?,
                opacity,
                fit,
            })
        }
        (None, Some(folder)) => {
            let (path, files) =
                image_folder(dir, &folder.text()?).map_err(|why| folder.fault(why))?;
            let every = match every {
                Some(field) => {
                    let seconds = field.within((1., 86400.))?;
                    if seconds.fract() != 0. {
                        return Err(field.fault("`every` tiene que ser un número entero"));
                    }
                    seconds as u32
                }
                None => 30,
            };
            Ok(Shape::Slides {
                folder: path,
                files,
                every,
                opacity,
                fit,
            })
        }
        (Some(_), Some(folder)) => Err(folder.fault("`folder` no va junto con `file`")),
        (None, None) => Err(fault(fields.at, "falta `file` o `folder` en `image`")),
    }
}

fn fit(fields: &mut Fields, usual: Fit) -> Checked<Fit> {
    if fields.get("fit").is_none() {
        return Ok(usual);
    }
    fields.choice(
        "fit",
        &[
            ("contain", Fit::Contain),
            ("cover", Fit::Cover),
            ("fill", Fit::Fill),
        ],
    )
}

fn cover(fields: &mut Fields) -> Checked<Shape> {
    Ok(Shape::Cover {
        opacity: fields.number_or("opacity", (0., 1.), 1.)?,
        fit: fit(fields, Fit::Cover)?,
    })
}

fn backdrop(fields: &mut Fields) -> Checked<Shape> {
    Ok(Shape::Backdrop {
        radius: fields.number_or("radius", LENGTH, 0.)?,
        frost: fields.number_or("frost", (0., 100.), 24.)?,
        saturation: fields.number_or("saturation", (0., 3.), 1.)?,
        refract: fields.number_or("refract", (0., 60.), 0.)?,
    })
}

fn spectrum(fields: &mut Fields) -> Checked<Shape> {
    Ok(Shape::Spectrum {
        bars: fields.whole_or("bars", (2., BANDS as f64), 32)?,
        gap: fields.number_or("gap", LENGTH, 1.)?,
        color: fields.ink_or_white("color")?,
        radius: fields.number_or("radius", LENGTH, 0.)?,
    })
}

/// `start` and `sweep`.
fn turn(fields: &mut Fields) -> Checked<(f32, f32)> {
    let start = fields.number_or("start", TURN, 0.)?;
    let sweep = match fields.get("sweep") {
        Some(field) => match field.within(TURN)? {
            0. => return Err(field.fault("`sweep` no puede ser 0")),
            sweep => sweep,
        },
        None => 360.,
    };
    Ok((start, sweep))
}

fn ring(fields: &mut Fields) -> Checked<Shape> {
    let (start, sweep) = turn(fields)?;
    let width = match fields.get("width") {
        Some(field) => match field.within(LENGTH)? {
            0. => return Err(field.fault("`width` tiene que ser mayor que 0")),
            width => width,
        },
        None => 8.,
    };
    Ok(Shape::Ring {
        source: gauge(fields)?,
        width,
        color: fields.ink_or_white("color")?,
        back: fields.ink("back")?,
        start,
        sweep,
        round: fields.flag("round")?,
    })
}

fn histogram(fields: &mut Fields) -> Checked<Shape> {
    Ok(Shape::Histogram {
        source: metric(fields)?,
        bars: fields.whole_or("bars", (2., 120.), 30)?,
        gap: fields.number_or("gap", LENGTH, 1.)?,
        color: fields.ink_or_white("color")?,
        radius: fields.number_or("radius", LENGTH, 0.)?,
    })
}

fn needle(dir: &Path, fields: &mut Fields) -> Checked<Shape> {
    let (start, sweep) = turn(fields)?;
    let file = fields.get("file");
    // The keys of the other kind of needle.
    let (others, why) = match file {
        Some(_) => (
            &["length", "tail", "width", "color", "round"][..],
            "no va junto con `file`",
        ),
        None => (&["pivot", "zoom"][..], "necesita `file`"),
    };
    for &key in others {
        if let Some(field) = fields.get(key) {
            return Err(field.fault(format!("`{key}` {why}")));
        }
    }
    let hand = match file {
        Some(file) => Hand::Image {
            file: image_file(dir, &file.text()?).map_err(|why| file.fault(why))?,
            pivot: match fields.get("pivot") {
                Some(field) => Some(field.pair((-10000., 10000.))?),
                None => None,
            },
            zoom: fields.number_or("zoom", (0.01, 20.), 1.)?,
        },
        None => Hand::Line {
            length: match fields.get("length") {
                Some(field) => Some(field.within(LENGTH)?),
                None => None,
            },
            tail: fields.number_or("tail", LENGTH, 0.)?,
            width: fields.number_or("width", LENGTH, 2.)?,
            color: fields.ink_or_white("color")?,
            round: fields.flag("round")?,
        },
    };
    Ok(Shape::Needle {
        source: gauge(fields)?,
        start,
        sweep,
        hand,
    })
}

fn outline(fields: &mut Fields) -> Checked<Shape> {
    let outline = fields.required("path")?.outline()?;
    let fill = fields.ink("fill")?;
    let color = fields.ink("color")?;
    if fill.is_none() && color.is_none() {
        return Err(fault(fields.at, "falta `fill` o `color` en `shape`"));
    }
    let width = fields.number_or("width", LENGTH, 1.)?;
    Ok(Shape::Outline {
        outline: Arc::new(outline),
        fill,
        stroke: color.map(|ink| (ink, width)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "[skin]\nformat = 1\nname = 'Prueba'\nsize = [100, 50]\n";

    const EXAMPLE: &str = r##"
[skin]
format = 1
name = "CPU"
size = [260, 120]
author = "ezequias12"

[vars]
soft = { value = "#ffffff99", label = "Texto suave" }
accent = "#ff8a3d"

[[meter]]
type = "box"
size = [260, 120]
fill = "#0b0b0bcc"
radius = 14

[[meter]]
type = "text"
at = [16, 34]
text = "{cpu.load}"
font_size = 34
weight = 600
color = "level:cpu.load"

[[meter]]
type = "text"
at = [244, 12.5]
text = "Año {time.year}"
align = "right"
color = "$soft"

[[meter]]
type = "bar"
at = [16, 80]
size = [228, 6]
source = "cpu.load"
color = "$accent"
back = "#fff2"

[[meter]]
type = "line"
at = [16, 90]
size = [228, 24]
source = "cpu.temp"
color = "level:cpu.temp $soft"
"##;

    /// Parses a text that does not use files.
    fn check(text: &str, vars: &[(&str, &str)]) -> Result<Skin, String> {
        let vars = vars
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        parse(Path::new("no-such-folder"), text, &vars)
    }

    fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
        Area { x, y, w, h }
    }

    #[test]
    fn the_example_is_read_whole() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(FILE), EXAMPLE).unwrap();
        let skin = Skin::load(dir.path(), &BTreeMap::new()).unwrap();
        let soft = Rgba([255, 255, 255, 0x99]);
        let font = |size, weight| Font {
            family: "Geist Mono".into(),
            size,
            weight,
            italic: false,
        };
        let var = |name: &str, label: &str, value: &str| Var {
            name: name.into(),
            label: label.into(),
            default: value.into(),
            value: value.into(),
        };
        let expected = Skin {
            name: "CPU".into(),
            author: "ezequias12".into(),
            license: String::new(),
            description: String::new(),
            category: String::new(),
            source: String::new(),
            tokens: false,
            themed: false,
            light: false,
            size: [260., 120.],
            vars: vec![
                var("soft", "Texto suave", "#ffffff99"),
                var("accent", "accent", "#ff8a3d"),
            ],
            meters: vec![
                Meter {
                    click: None,
                    show: None,
                    look: Look::default(),
                    area: area(0., 0., 260., 120.),
                    shape: Shape::Box {
                        fill: Some(Ink::Fixed(Rgba([11, 11, 11, 204]))),
                        radius: 14.,
                        border: None,
                    },
                },
                Meter {
                    click: None,
                    show: None,
                    look: Look::default(),
                    area: area(16., 34., 0., 0.),
                    shape: Shape::Text {
                        text: Template::parse("{cpu.load}").unwrap(),
                        font: font(34., 600),
                        color: Ink::Level(Metric::CpuLoad, Rgba([255; 4])),
                        align: Align::Start,
                        valign: Align::Start,
                        wrap: false,
                    },
                },
                Meter {
                    click: None,
                    show: None,
                    look: Look::default(),
                    area: area(244., 12.5, 0., 0.),
                    shape: Shape::Text {
                        text: Template::parse("Año {time.year}").unwrap(),
                        font: font(13., 400),
                        color: Ink::Fixed(soft),
                        align: Align::End,
                        valign: Align::Start,
                        wrap: false,
                    },
                },
                Meter {
                    click: None,
                    show: None,
                    look: Look::default(),
                    area: area(16., 80., 228., 6.),
                    shape: Shape::Bar {
                        source: Gauge {
                            source: Key::Metric(Metric::CpuLoad).into(),
                            min: 0.,
                            max: 100.,
                            smooth: false,
                        },
                        color: Ink::Fixed(Rgba([255, 0x8a, 0x3d, 255])),
                        back: Some(Ink::Fixed(Rgba([255, 255, 255, 0x22]))),
                        radius: 0.,
                        direction: Direction::Right,
                    },
                },
                Meter {
                    click: None,
                    show: None,
                    look: Look::default(),
                    area: area(16., 90., 228., 24.),
                    shape: Shape::Line {
                        source: Metric::CpuTemp,
                        color: Ink::Level(Metric::CpuTemp, soft),
                        width: 1.5,
                        fill: None,
                    },
                },
            ],
            fonts: Vec::new(),
        };
        assert_eq!(skin, expected);
    }

    #[test]
    fn the_caller_changes_the_value_and_not_the_default() {
        let skin = check(EXAMPLE, &[("accent", "#00f"), ("other", "x")]).unwrap();
        assert_eq!(skin.vars.len(), 2);
        assert_eq!(skin.vars[1].default, "#ff8a3d");
        assert_eq!(skin.vars[1].value, "#00f");
        let Shape::Bar { color, .. } = &skin.meters[3].shape else {
            panic!("expected a bar");
        };
        assert_eq!(*color, Ink::Fixed(Rgba([0, 0, 255, 255])));
    }

    #[test]
    fn a_wrong_value_of_the_user_names_the_variable() {
        assert_eq!(
            check(EXAMPLE, &[("accent", "naranja")]).unwrap_err(),
            "skin.toml:38: valor inválido en la variable `accent`: color inválido `naranja`"
        );
        let text = format!(
            "{HEAD}{}",
            r#"[vars]
low = 0
[[meter]]
type = "bar"
size = [9, 9]
source = "cpu.load"
min = "$low"
max = 50"#
        );
        assert!(check(&text, &[]).is_ok());
        assert_eq!(
            check(&text, &[("low", "80")]).unwrap_err(),
            "skin.toml:11: valor inválido en la variable `low`: `min` tiene que ser menor que `max`"
        );
        assert_eq!(
            check(&text, &[("low", "nan")]).unwrap_err(),
            "skin.toml:11: valor inválido en la variable `low`: `min` tiene que ser un número"
        );
    }

    #[test]
    fn colours_have_five_forms() {
        assert_eq!(color("#f80"), Some(Rgba([255, 136, 0, 255])));
        assert_eq!(color("#f808"), Some(Rgba([255, 136, 0, 136])));
        assert_eq!(color("#Ff8a3D"), Some(Rgba([255, 138, 61, 255])));
        assert_eq!(color("#ff8a3d01"), Some(Rgba([255, 138, 61, 1])));
        assert_eq!(color("transparent"), Some(Rgba([0; 4])));
        for wrong in [
            "", "#", "#zz", "ff8a3d", "#ff8a3", "#ñ1", "#€", "#+1+1+1", "#fff ",
        ] {
            assert_eq!(color(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn numbers_may_be_variables() {
        let text = format!(
            "{HEAD}{}",
            r#"[vars]
x = 0x10
r = 1.5
total = { value = 1_000 }
[[meter]]
type = "bar"
at = ["$x", -10]
size = [10, "2$x"]
radius = "$r"
source = "net.down"
max = "$total""#
        );
        let skin = check(&text, &[]).unwrap();
        let values: Vec<_> = skin.vars.iter().map(|v| v.value.as_str()).collect();
        assert_eq!(values, ["16", "1.5", "1000"]);
        assert_eq!(skin.meters[0].area, area(16., -10., 10., 216.));
        let Shape::Bar { source, radius, .. } = &skin.meters[0].shape else {
            panic!("expected a bar");
        };
        assert_eq!((source.min, source.max, *radius), (0., 1000., 1.5));
    }

    fn template(text: &str, vars: &[(&str, &str)]) -> Result<Template, String> {
        let text =
            format!("{HEAD}[vars]\na = 'A'\na_1 = 'B'\n[[meter]]\ntype = 'text'\ntext = '{text}'");
        match check(&text, vars)?.meters.remove(0).shape {
            Shape::Text { text, .. } => Ok(text),
            other => panic!("expected a text: {other:?}"),
        }
    }

    #[test]
    fn variables_are_replaced_once_and_with_the_longest_name() {
        assert_eq!(template("$a-$a_1 $$a $a", &[]), Template::parse("A-B $a A"));
        assert_eq!(template("$a", &[("a", "$a_1")]), Template::parse("$a_1"));
    }

    #[test]
    fn braces_in_a_variable_are_plain_text() {
        for (value, escaped) in [
            ("{", "{{"),
            ("}", "}}"),
            ("{cpu.load}", "{{cpu.load}}"),
            ("{{}", "{{{{}}"),
        ] {
            assert_eq!(
                template("$a {cpu.temp}", &[("a", value)]),
                Template::parse(&format!("{escaped} {{cpu.temp}}"))
            );
        }
    }

    /// A bar whose own keys begin at line 10.
    fn bar_with(keys: &str) -> Result<Skin, String> {
        let text = "[vars]\nlimit = 80\n[[meter]]\ntype = 'bar'\nsize = [9, 9]\n";
        check(&format!("{HEAD}{text}{keys}"), &[])
    }

    #[test]
    fn a_source_may_be_a_calculation() {
        let gauge = |keys: &str| match bar_with(keys)?.meters.remove(0).shape {
            Shape::Bar { source, .. } => Ok::<_, String>(source),
            other => panic!("expected a bar: {other:?}"),
        };
        assert_eq!(
            gauge("source = '= net.down + $limit'\nmax = 5"),
            Ok(Gauge {
                source: Expr::parse("net.down + 80").unwrap(),
                min: 0.,
                max: 5.,
                smooth: false,
            })
        );
        for source in ["= net.down + net.up", "= cpu.load"] {
            assert_eq!(
                gauge(&format!("source = '{source}'")),
                Err(format!(
                    "skin.toml:7: falta `max`: `{source}` no tiene una escala natural"
                ))
            );
        }
    }

    #[test]
    fn any_meter_may_have_a_condition() {
        let skin = bar_with("source = 'cpu.load'\nshow = 'cpu.temp > $limit'").unwrap();
        assert_eq!(skin.meters[0].show, Expr::parse("cpu.temp > 80").ok());
        assert_eq!(
            bar_with("source = 'cpu.load'\nshow = 'cpu.temp > $limit)'").unwrap_err(),
            "skin.toml:11: valor inválido en la variable `limit`: \
             cálculo inválido: no se esperaba `)`"
        );
    }

    #[test]
    fn metrics_include_those_of_the_calculations() {
        let skin = bar_with(
            "source = '= net.down + net.up + time.hour'\nmax = 9\nshow = 'cpu.temp > 1'\n\
             [[meter]]\ntype = 'text'\ntext = '{= disk.read :1}'",
        );
        assert_eq!(
            skin.unwrap().metrics().collect::<Vec<_>>(),
            [
                Metric::CpuTemp,
                Metric::NetDown,
                Metric::NetUp,
                Metric::DiskRead
            ]
        );
    }

    #[test]
    fn long_texts_are_refused() {
        let long = "ñ".repeat(1000);
        assert!(template("$a", &[("a", &long)]).is_ok());
        let e = template("$a.", &[("a", &long)]).unwrap_err();
        assert!(e.contains("variable `a`: `text` supera los 1000"), "{e}");
    }

    #[test]
    fn errors_name_the_line_and_the_reason() {
        #[track_caller]
        fn fails(text: &str, line: usize, why: &str) {
            let e = check(text, &[]).unwrap_err();
            assert!(
                e.starts_with(&format!("skin.toml:{line}: {why}")),
                "{text}\n{e}"
            );
        }

        for (text, line, why) in [
            (
                "[skin]\nformat = 2\nnew = 1",
                2,
                "el formato 2 no es compatible con esta versión",
            ),
            ("\n[skin]\nname = 'a'", 2, "falta `format` en `[skin]`"),
            (
                "[skin]\nformat = 1\nname = 'a'\nsize = [7, 10]",
                4,
                "`size` tiene que estar entre 8 y 4096",
            ),
            (
                "[skin]\nformat = 1\nname = 'a'\nsize = ['9', 10]",
                4,
                "`size` tiene que ser un número",
            ),
        ] {
            fails(text, line, why);
        }

        // After the header, from line 5.
        for (text, line, why) in [
            ("otra = 1", 5, "clave desconocida `otra` en `[skin]`"),
            ("[extra]", 5, "clave desconocida `extra` en la raíz"),
            ("a = ", 5, "TOML inválido: "),
            (
                "[[meter]]\ntype = 'box'\nsize = [9, 9]\nfill = 'linear #fff #000'",
                8,
                "`linear` necesita un ángulo",
            ),
            (
                "[[meter]]\ntype = 'box'\nsize = [9, 9]\nfill = 'radial #fff'",
                8,
                "un degradado lleva de 2 a 6 colores",
            ),
            (
                "[[meter]]\ntype = 'box'\nsize = [9, 9]\nfill = 'radial #fff 9 #000'",
                8,
                "color inválido `9`",
            ),
            (
                "[[meter]]\ntype = 'box'\nsize = [9, 9]\nfill = 'radial #fff 80% #000 20%'",
                8,
                "las posiciones del degradado",
            ),
            (
                "[[meter]]\ntype = 'box'\nsize = [9, 9]\nfill = '#fff'\nclip = [1, 2]",
                9,
                "`clip` tiene que ser una lista de cuatro números",
            ),
            (
                "[[meter]]\ntype = 'box'\nsize = [9, 9]\nfill = '#fff'\nshadow = 'level:cpu.load'",
                9,
                "color inválido",
            ),
            (
                "[[meter]]\ntype = 'text'\ntext = 'x'\nclick = 'panel'",
                8,
                "`click` necesita `size`",
            ),
            (
                "[[meter]]\ntype = 'box'\nfill = '#fff'\nsize = [9, 9]\nclick = 'http://a'",
                9,
                "`click` no admite `http://a`",
            ),
            ("[vars]\nAcc = 1", 6, "nombre de variable inválido `Acc`"),
            ("[vars]\na = true", 6, "`a` tiene que ser un texto o un"),
            ("[vars]\na = nan", 6, "`a` tiene que ser un texto o un"),
            ("[vars]\na = {}", 6, "falta `value` en la variable `a`"),
            (
                "[vars]\na = {value = 1, x = 2}",
                6,
                "clave desconocida `x` en la variable `a`",
            ),
            ("[meter]", 5, "los elementos se escriben con `[[meter]]`"),
            ("\n[[meter]]\nat = [0, 0]", 6, "falta `type` en `[[meter]]`"),
        ] {
            fails(&format!("{HEAD}{text}"), line, why);
        }

        // The meter begins at line 5 and these keys at line 7.
        for (kind, keys, line, why) in [
            ("txt", "", 6, "tipo desconocido `txt`"),
            ("text", "", 5, "falta `text` en `text`"),
            (
                "text",
                "text = 'a'\ncolour = '#fff'",
                8,
                "clave desconocida `colour` en `text`",
            ),
            ("text", "text = '$x'", 7, "la variable `$x` no existe"),
            ("text", "text = '5 $'", 7, "falta el nombre de la variable"),
            ("text", "text = '{cpu.x}'", 7, "dato desconocido `cpu.x`"),
            (
                "text",
                "text = 'a'\nfont_size = 3",
                8,
                "`font_size` tiene que estar entre 4 y 500",
            ),
            (
                "text",
                "weight = 450.5",
                7,
                "`weight` tiene que ser un número entero",
            ),
            (
                "text",
                "italic = 1",
                7,
                "`italic` tiene que ser `true` o `false`",
            ),
            (
                "text",
                "text = 'a'\nalign = 'top'",
                8,
                "`align` no admite `top`; opciones: `left`, `center`, `right`",
            ),
            (
                "text",
                "text = 'a'\nat = [\n0,\ninf]",
                10,
                "`at` tiene que ser un número",
            ),
            (
                "text",
                "text = 'a'\nat = [0, 10001]",
                8,
                "`at` tiene que estar entre -10000 y 10000",
            ),
            (
                "text",
                "text = 'a'\nsize = [1]",
                8,
                "`size` tiene que ser una lista de dos números",
            ),
            ("box", "size = [1, 1]", 5, "falta `fill` o `border`"),
            ("box", "fill = '#zz'", 7, "color inválido `#zz`"),
            ("box", "fill = '#fff'", 5, "falta `size` en `box`"),
            (
                "box",
                "fill = 'level:cpu.x'",
                7,
                "métrica desconocida `cpu.x`",
            ),
            ("bar", "size = [1, 1]", 5, "falta `source` en `bar`"),
            ("bar", "source = 'cpu.load'", 5, "falta `size` en `bar`"),
            (
                "bar",
                "source = 'net.down'",
                5,
                "falta `max`: `net.down` no tiene una escala natural",
            ),
            (
                "bar",
                "source = 'cpu.name'",
                7,
                "`cpu.name` no es un dato numérico",
            ),
            (
                "bar",
                "source = 'cpu.load'\nmin = 100",
                8,
                "`min` tiene que ser menor que `max`",
            ),
            ("bar", "source = '= sen(1)'", 7, "función desconocida `sen`"),
            (
                "text",
                "text = 'a'\nshow = '(1'",
                8,
                "cálculo inválido: falta cerrar un paréntesis",
            ),
            (
                "text",
                "text = 'a'\nshow = true",
                8,
                "`show` tiene que ser un texto",
            ),
            (
                "text",
                "text = '{= 1 +}'",
                7,
                "cálculo inválido: falta un valor",
            ),
            (
                "line",
                "source = '= cpu.load'",
                7,
                "`source` tiene que ser una métrica",
            ),
            (
                "line",
                "source = 'time.second'",
                7,
                "`source` tiene que ser una métrica",
            ),
            (
                "line",
                "source = 'dgpu.limit'",
                7,
                "`dgpu.limit` no es un dato numérico",
            ),
            ("ring", "size = [1, 1]", 5, "falta `source` en `ring`"),
            ("ring", "source = 'cpu.load'", 5, "falta `size` en `ring`"),
            (
                "ring",
                "source = 'net.down'",
                5,
                "falta `max`: `net.down` no tiene una escala natural",
            ),
            ("ring", "start = 1\nsweep = 0", 8, "`sweep` no puede ser 0"),
            (
                "ring",
                "sweep = -361",
                7,
                "`sweep` tiene que estar entre -360 y 360",
            ),
            (
                "ring",
                "start = 361",
                7,
                "`start` tiene que estar entre -360 y 360",
            ),
            (
                "ring",
                "start = 5\nwidth = 0",
                8,
                "`width` tiene que ser mayor que 0",
            ),
            (
                "ring",
                "source = 'cpu.load'\nround = 1",
                8,
                "`round` tiene que ser `true` o `false`",
            ),
            (
                "histogram",
                "source = 'cpu.load'",
                5,
                "falta `size` en `histogram`",
            ),
            (
                "histogram",
                "source = '= cpu.load'",
                7,
                "`source` tiene que ser una métrica",
            ),
            (
                "histogram",
                "source = 'cpu.load'\nbars = 1",
                8,
                "`bars` tiene que estar entre 2 y 120",
            ),
            (
                "histogram",
                "source = 'cpu.load'\nbars = 121",
                8,
                "`bars` tiene que estar entre 2 y 120",
            ),
            (
                "histogram",
                "source = 'cpu.load'\nbars = 2.5",
                8,
                "`bars` tiene que ser un número entero",
            ),
            ("needle", "size = [1, 1]", 5, "falta `source` en `needle`"),
            (
                "needle",
                "source = 'cpu.load'",
                5,
                "falta `size` en `needle`",
            ),
            ("needle", "sweep = 0", 7, "`sweep` no puede ser 0"),
            (
                "needle",
                "source = 'cpu.load'\npivot = [1, 1]",
                8,
                "`pivot` necesita `file`",
            ),
            (
                "needle",
                "source = 'cpu.load'\nzoom = 2",
                8,
                "`zoom` necesita `file`",
            ),
            (
                "needle",
                "file = 'a.png'\nlength = 2",
                8,
                "`length` no va junto con `file`",
            ),
            (
                "needle",
                "file = 'a.png'\ntail = 2",
                8,
                "`tail` no va junto con `file`",
            ),
            (
                "needle",
                "file = 'a.png'\nwidth = 2",
                8,
                "`width` no va junto con `file`",
            ),
            (
                "needle",
                "file = 'a.png'\ncolor = '#fff'",
                8,
                "`color` no va junto con `file`",
            ),
            (
                "needle",
                "file = 'a.png'\nround = true",
                8,
                "`round` no va junto con `file`",
            ),
            (
                "needle",
                "\nfile = '../a.png'",
                8,
                "la ruta `../a.png` tiene que quedar dentro",
            ),
            ("shape", "fill = '#fff'", 5, "falta `path` en `shape`"),
            (
                "shape",
                "path = 'M0 0h1'",
                5,
                "falta `fill` o `color` en `shape`",
            ),
            (
                "shape",
                "\npath = 'M0 0x'",
                8,
                "camino inválido: no se esperaba `x`",
            ),
            (
                "shape",
                "path = 'M0 0h1'\nfill = '#fff'\nclick = 'panel'",
                9,
                "`click` necesita `size`",
            ),
            (
                "shape",
                "path = 'M0 0h1'\nfill = '#fff'\nbars = 3",
                9,
                "clave desconocida `bars` en `shape`",
            ),
            ("backdrop", "", 5, "falta `size` en `backdrop`"),
            (
                "backdrop",
                "size = [9, 9]\nfrost = 101",
                8,
                "`frost` tiene que estar entre 0 y 100",
            ),
            (
                "backdrop",
                "size = [9, 9]\nsaturation = 3.5",
                8,
                "`saturation` tiene que estar entre 0 y 3",
            ),
            (
                "backdrop",
                "size = [9, 9]\nfill = '#fff'",
                8,
                "clave desconocida `fill` en `backdrop`",
            ),
        ] {
            let text = format!("{HEAD}[[meter]]\ntype = '{kind}'\n{keys}");
            fails(&text, line, why);
        }

        assert_eq!(
            check("", &[]).unwrap_err(),
            "skin.toml: falta la tabla `[skin]`"
        );
    }

    /// A skin with only one meter, whose own keys begin at line 8.
    fn only(dir: &Path, kind: &str, keys: &str) -> Result<Skin, String> {
        let text = format!("{HEAD}[[meter]]\ntype = '{kind}'\nsize = [9, 9]\n{keys}");
        parse(dir, &text, &BTreeMap::new())
    }

    fn shape(kind: &str, keys: &str) -> Shape {
        let skin = only(Path::new("no-such-folder"), kind, keys);
        skin.unwrap().meters.remove(0).shape
    }

    const WHITE: Ink = Ink::Fixed(Rgba([255; 4]));
    const RED: Ink = Ink::Fixed(Rgba([255, 0, 0, 255]));

    #[test]
    fn a_text_may_hang_from_centre_on_or_sit_on_its_y() {
        let valign = |keys: &str| match shape("text", &format!("text = 'a'\n{keys}")) {
            Shape::Text { valign, .. } => valign,
            other => panic!("{other:?}"),
        };
        assert_eq!(valign(""), Align::Start);
        assert_eq!(valign("valign = 'top'"), Align::Start);
        assert_eq!(valign("valign = 'center'"), Align::Center);
        assert_eq!(valign("valign = 'bottom'"), Align::End);
        let e = only(Path::new("x"), "text", "text = 'a'\nvalign = 'middle'").unwrap_err();
        assert!(e.contains("valign"), "{e}");
    }

    fn load(min: f64, max: f64) -> Gauge {
        Gauge {
            source: Key::Metric(Metric::CpuLoad).into(),
            min,
            max,
            smooth: false,
        }
    }

    #[test]
    fn rings_are_read_with_their_defaults() {
        assert_eq!(
            shape("ring", "source = 'cpu.load'"),
            Shape::Ring {
                source: load(0., 100.),
                width: 8.,
                color: WHITE,
                back: None,
                start: 0.,
                sweep: 360.,
                round: false,
            }
        );
        let keys = "source = 'cpu.load'\nmin = 5\nmax = 50\nwidth = 0.5\ncolor = '#f00'\n\
                    back = 'level:cpu.temp'\nstart = -135\nsweep = -270\nround = true";
        assert_eq!(
            shape("ring", keys),
            Shape::Ring {
                source: load(5., 50.),
                width: 0.5,
                color: RED,
                back: Some(Ink::Level(Metric::CpuTemp, Rgba([255; 4]))),
                start: -135.,
                sweep: -270.,
                round: true,
            }
        );
    }

    #[test]
    fn covers_and_spectrums_are_read_with_their_defaults() {
        assert_eq!(
            shape("cover", ""),
            Shape::Cover {
                opacity: 1.,
                fit: Fit::Cover,
            }
        );
        assert_eq!(
            shape("cover", "opacity = 0.5\nfit = 'contain'"),
            Shape::Cover {
                opacity: 0.5,
                fit: Fit::Contain,
            }
        );
        assert_eq!(
            shape("spectrum", "bars = 64"),
            Shape::Spectrum {
                bars: 64,
                gap: 1.,
                color: WHITE,
                radius: 0.,
            }
        );
    }

    #[test]
    fn backdrops_are_read_with_their_defaults() {
        let usual = Shape::Backdrop {
            radius: 0.,
            frost: 24.,
            saturation: 1.,
            refract: 0.,
        };
        assert_eq!(shape("backdrop", ""), usual);
        let keys = "radius = 28\nfrost = 0\nsaturation = 1.8\nrefract = 16";
        let glass = Shape::Backdrop {
            radius: 28.,
            frost: 0.,
            saturation: 1.8,
            refract: 16.,
        };
        assert_eq!(shape("backdrop", keys), glass);
        let skin = only(Path::new("no-such-folder"), "backdrop", "").unwrap();
        assert!(skin.glass());
        let skin = only(Path::new("no-such-folder"), "box", "fill = '#fff'").unwrap();
        assert!(!skin.glass());
    }

    #[test]
    fn histograms_are_read_with_their_defaults() {
        assert_eq!(
            shape("histogram", "source = 'net.down'"),
            Shape::Histogram {
                source: Metric::NetDown,
                bars: 30,
                gap: 1.,
                color: WHITE,
                radius: 0.,
            }
        );
        let keys = "source = 'cpu.load'\nbars = 120\ngap = 0\ncolor = '#f00'\nradius = 2";
        assert_eq!(
            shape("histogram", keys),
            Shape::Histogram {
                source: Metric::CpuLoad,
                bars: 120,
                gap: 0.,
                color: RED,
                radius: 2.,
            }
        );
    }

    #[test]
    fn needles_are_a_line_or_an_image() {
        assert_eq!(
            shape("needle", "source = 'cpu.load'"),
            Shape::Needle {
                source: load(0., 100.),
                start: 0.,
                sweep: 360.,
                hand: Hand::Line {
                    length: None,
                    tail: 0.,
                    width: 2.,
                    color: WHITE,
                    round: false,
                },
            }
        );
        let keys = "source = 'cpu.load'\nmax = 50\nstart = -90\nsweep = 180\nlength = 30\n\
                    tail = 4\nwidth = 3\ncolor = '#f00'\nround = true";
        assert_eq!(
            shape("needle", keys),
            Shape::Needle {
                source: load(0., 50.),
                start: -90.,
                sweep: 180.,
                hand: Hand::Line {
                    length: Some(30.),
                    tail: 4.,
                    width: 3.,
                    color: RED,
                    round: true,
                },
            }
        );

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.png");
        let image = |keys: &str| {
            let keys = format!("source = 'cpu.load'\nfile = 'a.png'\n{keys}");
            only(dir.path(), "needle", &keys)
        };
        let e = image("").unwrap_err();
        assert_eq!(e, "skin.toml:9: el archivo `a.png` no existe");
        fs::write(&file, "x").unwrap();
        for (keys, pivot, zoom) in [
            ("", None, 1.),
            ("pivot = [4, 80.5]\nzoom = 0.5", Some([4., 80.5]), 0.5),
        ] {
            let skin = image(keys).unwrap();
            // A change in the image reloads the skin.
            assert!(skin.files(dir.path()).contains(&file));
            let Shape::Needle { hand, .. } = &skin.meters[0].shape else {
                panic!("{skin:?}");
            };
            let file = file.clone();
            assert_eq!(*hand, Hand::Image { file, pivot, zoom });
        }
        for zoom in ["0", "20.5"] {
            let e = image(&format!("zoom = {zoom}")).unwrap_err();
            assert!(e.contains(":10: `zoom` tiene que estar entre"), "{e}");
        }
    }

    #[test]
    fn shapes_are_read_with_their_defaults() {
        let outline = |path: &str| Arc::new(Outline::parse(path).unwrap());
        assert_eq!(
            shape("shape", "path = 'M0 0h5v5z'\nfill = '#f00'"),
            Shape::Outline {
                outline: outline("M0 0h5v5z"),
                fill: Some(RED),
                stroke: None,
            }
        );
        // Without a size, and with a variable.
        let text = "[vars]\nside = 7\n[[meter]]\ntype = 'shape'\npath = 'M0 0h$side'\n";
        for (keys, width) in [("color = '#fff'", 1.), ("color = '#fff'\nwidth = 3", 3.)] {
            let skin = check(&format!("{HEAD}{text}{keys}"), &[]).unwrap();
            assert_eq!(
                skin.meters[0].shape,
                Shape::Outline {
                    outline: outline("M0 0h7"),
                    fill: None,
                    stroke: Some((WHITE, width)),
                }
            );
        }
    }

    #[test]
    fn paths_may_be_longer_than_other_texts() {
        let long = |count: usize| {
            let keys = format!("fill = '#fff'\npath = 'M0 0{}'", " ".repeat(count - 4));
            only(Path::new("no-such-folder"), "shape", &keys)
        };
        assert!(long(20_000).is_ok());
        assert_eq!(
            long(20_001).unwrap_err(),
            "skin.toml:9: `path` supera los 20000 caracteres"
        );
    }

    #[test]
    fn metrics_include_those_of_every_colour() {
        let metrics = |kind: &str, keys: &str| {
            let skin = only(Path::new("no-such-folder"), kind, keys).unwrap();
            skin.metrics().collect::<Vec<_>>()
        };
        let (load, temp, ram) = (Metric::CpuLoad, Metric::CpuTemp, Metric::Ram);
        let colour = "source = 'cpu.load'\ncolor = 'level:cpu.temp'";
        assert_eq!(
            metrics("ring", &format!("{colour}\nback = 'level:memory.ram'")),
            [load, temp, ram]
        );
        assert_eq!(metrics("histogram", colour), [load, temp]);
        assert_eq!(metrics("needle", colour), [load, temp]);
        assert_eq!(
            metrics(
                "shape",
                "path = 'M0 0h1'\nfill = 'level:cpu.temp'\ncolor = 'level:memory.ram'"
            ),
            [temp, ram]
        );
    }

    #[test]
    fn variables_and_meters_have_a_limit() {
        let vars = |count| {
            let vars: String = (0..count).map(|i| format!("v{i} = 1\n")).collect();
            check(&format!("{HEAD}[vars]\n{vars}"), &[])
        };
        assert!(vars(64).is_ok());
        assert_eq!(
            vars(65).unwrap_err(),
            "skin.toml:70: la skin supera las 64 variables"
        );
        let meters = |count| {
            let meter = "[[meter]]\ntype = 'text'\ntext = 'a'\n";
            check(&format!("{HEAD}{}", meter.repeat(count)), &[])
        };
        assert!(meters(256).is_ok());
        assert_eq!(
            meters(257).unwrap_err(),
            "skin.toml:773: la skin supera los 256 elementos"
        );
    }

    #[test]
    fn unreadable_files_have_no_line() {
        let dir = tempfile::tempdir().unwrap();
        let load = || Skin::load(dir.path(), &BTreeMap::new()).unwrap_err();
        assert_eq!(load(), "skin.toml: el archivo no existe");
        fs::write(dir.path().join(FILE), b"# \xff").unwrap();
        assert_eq!(load(), "skin.toml: el archivo no es UTF-8");
        fs::write(dir.path().join(FILE), "#".repeat(256 * 1024 + 1)).unwrap();
        assert_eq!(load(), "skin.toml: el archivo supera los 256 KB");
    }

    fn with_image(dir: &Path, file: &str) -> Result<Skin, String> {
        let text = format!("{HEAD}[[meter]]\ntype = 'image'\nfile = '{file}'");
        parse(dir, &text, &BTreeMap::new())
    }

    #[test]
    fn images_stay_in_the_folder() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("skin");
        fs::create_dir_all(dir.join("img")).unwrap();
        fs::create_dir(dir.join("dir.png")).unwrap();
        // Most of them exist, so that only the rule can refuse them.
        for file in ["x.png", "skin/x.exe", "skin/img/a.png", "skin/B.JPeG"] {
            fs::write(root.path().join(file), "x").unwrap();
        }
        let big = fs::File::create(dir.join("big.png")).unwrap();
        big.set_len(ASSET_LIMIT + 1).unwrap();
        let outside = "tiene que quedar dentro de la carpeta";
        for (file, why) in [
            ("../x.png", outside),
            ("img/../../x.png", outside),
            (".. /x.png", outside),
            ("C:/x.png", outside),
            ("/x.png", outside),
            ("a\\b.png", outside),
            ("img\\a.png", outside),
            ("//srv/x.png", outside),
            ("img/a.png:b.png", outside),
            ("", outside),
            ("x.exe", "no es PNG ni JPG"),
            ("none.png", "no existe"),
            ("dir.png", "no es un archivo"),
            ("big.png", "supera los 8 MB"),
        ] {
            let e = with_image(&dir, file).unwrap_err();
            assert!(e.starts_with("skin.toml:7: ") && e.contains(why), "{e}");
        }
        assert!(with_image(&dir, "B.JPeG").is_ok());
        assert_eq!(
            with_image(&dir, "img/a.png").unwrap().meters[0].shape,
            Shape::Image {
                file: dir.join("img/a.png"),
                opacity: 1.,
                fit: Fit::Contain,
            }
        );
    }

    #[test]
    fn slideshows_take_the_photos_of_a_folder() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("skin");
        let photos = dir.join("fotos");
        fs::create_dir_all(photos.join("dir.png")).unwrap();
        fs::create_dir(dir.join("empty")).unwrap();
        for file in ["b.jpg", "a.PNG", "notes.txt"] {
            fs::write(photos.join(file), "x").unwrap();
        }
        fs::write(dir.join("x.png"), "x").unwrap();
        let big = fs::File::create(photos.join("big.png")).unwrap();
        big.set_len(ASSET_LIMIT + 1).unwrap();
        let load = |fields: &str| {
            let text = format!("{HEAD}[[meter]]\ntype = 'image'\n{fields}");
            parse(&dir, &text, &BTreeMap::new())
        };
        // Other files, folders and photos too big for memory are skipped.
        assert_eq!(
            load("folder = 'fotos'\nfit = 'cover'").unwrap().meters[0].shape,
            Shape::Slides {
                folder: photos.clone(),
                files: vec![photos.join("a.PNG"), photos.join("b.jpg")],
                every: 30,
                opacity: 1.,
                fit: Fit::Cover,
            }
        );
        let skin = load("folder = 'fotos'\nevery = 5").unwrap();
        let Shape::Slides { every, .. } = skin.meters[0].shape else {
            panic!("not a slideshow");
        };
        assert_eq!(every, 5);
        // Adding or removing a photo changes the date of the folder.
        assert!(skin.files(&dir).contains(&photos));
        // Until the user adds photos, it draws nothing.
        let skin = load("folder = 'empty'").unwrap();
        assert!(matches!(&skin.meters[0].shape, Shape::Slides { files, .. } if files.is_empty()));
        for (fields, why) in [
            ("folder = 'none'", "la carpeta `none` no existe"),
            ("folder = 'x.png'", "`x.png` no es una carpeta"),
            (
                "folder = '../skin/fotos'",
                "tiene que quedar dentro de la carpeta",
            ),
            (
                "folder = 'fotos'\nfile = 'x.png'",
                "`folder` no va junto con `file`",
            ),
            ("file = 'x.png'\nevery = 5", "`every` necesita `folder`"),
            (
                "folder = 'fotos'\nevery = 0",
                "`every` tiene que estar entre 1 y 86400",
            ),
            (
                "folder = 'fotos'\nevery = 1.5",
                "`every` tiene que ser un número entero",
            ),
            ("fit = 'cover'", "falta `file` o `folder` en `image`"),
        ] {
            let e = load(fields).unwrap_err();
            assert!(e.contains(why), "{fields}: {e}");
        }
    }

    #[test]
    fn links_are_not_followed() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("skin");
        let target = root.path().join("target");
        fs::create_dir(&dir).unwrap();
        fs::create_dir(&target).unwrap();
        fs::write(target.join("a.png"), "x").unwrap();
        // Unlike symbolic links, junctions need no privileges.
        let junction = |name: &str| {
            let done = std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .args([&dir.join(name), &target])
                .output()
                .unwrap();
            assert!(done.status.success());
        };
        junction("img");
        let e = with_image(&dir, "img/a.png").unwrap_err();
        assert!(e.contains("pasa por un enlace"), "{e}");
        junction("fonts");
        let e = parse(&dir, HEAD, &BTreeMap::new()).unwrap_err();
        assert!(e.contains("`fonts` tiene que ser una carpeta"), "{e}");
    }

    #[test]
    fn fonts_are_listed_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let fonts = dir.path().join("fonts");
        fs::create_dir_all(fonts.join("dir.ttf")).unwrap();
        for file in ["b.ttf", "c.ttc", "a.OTF", "readme.txt"] {
            fs::write(fonts.join(file), "x").unwrap();
        }
        let load = || parse(dir.path(), HEAD, &BTreeMap::new()).map(|skin| skin.fonts);
        let expected = ["a.OTF", "b.ttf", "c.ttc"].map(|name| fonts.join(name));
        assert_eq!(load().unwrap(), expected);
        for i in 3..16 {
            fs::write(fonts.join(format!("{i}.ttf")), "x").unwrap();
        }
        assert_eq!(load().unwrap().len(), 16);
        fs::write(fonts.join("extra.ttf"), "x").unwrap();
        assert!(load().unwrap_err().contains("supera los 16 archivos"));
        fs::remove_file(fonts.join("extra.ttf")).unwrap();
        let big = fs::File::create(fonts.join("b.ttf")).unwrap();
        big.set_len(ASSET_LIMIT + 1).unwrap();
        assert!(load().unwrap_err().contains("`b.ttf` supera los 8 MB"));
    }

    #[test]
    fn a_truncated_file_never_panics() {
        for end in (0..EXAMPLE.len()).filter(|i| EXAMPLE.is_char_boundary(*i)) {
            if let Err(e) = check(&EXAMPLE[..end], &[]) {
                assert!(e.starts_with("skin.toml:"), "{e}");
            }
        }
    }

    #[test]
    fn pack_metadata_and_shared_tokens_support_dark_and_light_themes() {
        let root = tempfile::tempdir().unwrap();
        let pack = root.path().join("fluent");
        let skin_dir = pack.join("reloj");
        fs::create_dir_all(&skin_dir).unwrap();
        fs::write(
            pack.join(PACK_FILE),
            "[pack]\nname = \"Fluent\"\ndescription = \"Vidrio\"\nstyle = \"Win11\"\n\
             [categories]\nreloj = \"Reloj\"\n",
        )
        .unwrap();
        fs::write(
            pack.join(TOKENS_FILE),
            "[tokens]\nradius_card = 20\nfont_ui = \"Segoe UI Variable Text\"\n\
             [themes.dark]\nsurface = \"#111111cc\"\ntext = \"#f0f0f0\"\n\
             [themes.light]\nsurface = \"#f8f8f8d9\"\ntext = \"#181818\"\n",
        )
        .unwrap();
        fs::write(
            skin_dir.join(FILE),
            "[skin]\nformat = 1\nname = \"Reloj\"\ncategory = \"Reloj\"\ntokens = true\nsize = [200, 100]\n\
             [vars]\ntheme = { value = \"dark\", label = \"Tema\" }\n\
             [[meter]]\ntype = \"box\"\nsize = [200, 100]\nradius = \"$radius_card\"\nfill = \"$surface\"\n\
             [[meter]]\ntype = \"text\"\ntext = \"Hola\"\nfont = \"$font_ui\"\ncolor = \"$text\"\n",
        )
        .unwrap();

        let meta = Pack::load(&pack).unwrap();
        assert_eq!(meta.name, "Fluent");
        assert_eq!(meta.categories["reloj"], "Reloj");

        let dark = Skin::load(&skin_dir, &BTreeMap::new()).unwrap();
        assert!(dark.tokens && dark.themed);
        assert!(dark.files(&skin_dir).contains(&pack.join(TOKENS_FILE)));
        assert!(matches!(
            dark.meters[0].shape,
            Shape::Box {
                fill: Some(Ink::Fixed(Rgba([0x11, 0x11, 0x11, 0xcc]))),
                radius: 20.,
                ..
            }
        ));

        let light = Skin::load(
            &skin_dir,
            &BTreeMap::from([("theme".into(), "light".into())]),
        )
        .unwrap();
        assert!(matches!(
            light.meters[0].shape,
            Shape::Box {
                fill: Some(Ink::Fixed(Rgba([0xf8, 0xf8, 0xf8, 0xd9]))),
                ..
            }
        ));

        let bad = Skin::load(
            &skin_dir,
            &BTreeMap::from([("theme".into(), "sepia".into())]),
        )
        .unwrap_err();
        assert!(bad.contains("theme"), "{bad}");
    }

    #[test]
    fn pack_scale_is_optional_and_clamped() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        for (raw, expected) in [
            (Some("75"), Some(75)),
            (Some("9999"), Some(300)),
            (Some("10"), Some(50)),
            (Some("\"75\""), None),
            (Some("75.5"), None),
            (Some("true"), None),
            (None, None),
        ] {
            let text = match raw {
                Some(v) => format!("[pack]\nname = \"P\"\nscale = {v}\n"),
                None => "[pack]\nname = \"P\"\n".to_owned(),
            };
            fs::write(dir.join(PACK_FILE), text).unwrap();
            assert_eq!(Pack::load(dir).unwrap().scale, expected, "raw={raw:?}");
        }
    }

    #[test]
    fn variables_may_take_a_token_and_follow_the_theme_until_changed() {
        let root = tempfile::tempdir().unwrap();
        let pack = root.path().join("cristal");
        let skin_dir = pack.join("sistema");
        fs::create_dir_all(&skin_dir).unwrap();
        fs::write(
            pack.join(TOKENS_FILE),
            "[themes.dark]\nblue = \"#0a84ff\"\n[themes.light]\nblue = \"#007aff\"\n",
        )
        .unwrap();
        let file = |accent: &str| {
            let text = format!(
                "[skin]\nformat = 1\nname = \"Sistema\"\ntokens = true\nsize = [100, 100]\n\
                 [vars]\ntheme = \"dark\"\naccent = {{ value = \"{accent}\", label = \"Color\" }}\n\
                 [[meter]]\ntype = \"box\"\nsize = [100, 100]\nfill = \"$accent\"\n"
            );
            fs::write(skin_dir.join(FILE), text).unwrap();
        };
        let fill = |skin: &Skin| match &skin.meters[0].shape {
            Shape::Box {
                fill: Some(Ink::Fixed(color)),
                ..
            } => *color,
            other => panic!("{other:?}"),
        };
        file("$blue");
        let dark = Skin::load(&skin_dir, &BTreeMap::new()).unwrap();
        assert_eq!(dark.vars[1].default, "#0a84ff");
        assert_eq!(dark.vars[1].value, "#0a84ff");
        assert_eq!(fill(&dark), Rgba([0x0a, 0x84, 0xff, 0xff]));
        let light = BTreeMap::from([("theme".into(), "light".into())]);
        let light = Skin::load(&skin_dir, &light).unwrap();
        assert_eq!(light.vars[1].default, "#007aff");
        assert_eq!(fill(&light), Rgba([0x00, 0x7a, 0xff, 0xff]));
        // A colour chosen by the user stays in both themes.
        let chosen = BTreeMap::from([
            ("theme".into(), "light".into()),
            ("accent".into(), "#ff8800".into()),
        ]);
        let chosen = Skin::load(&skin_dir, &chosen).unwrap();
        assert_eq!(chosen.vars[1].default, "#007aff");
        assert_eq!(fill(&chosen), Rgba([0xff, 0x88, 0x00, 0xff]));
        file("$nope");
        let bad = Skin::load(&skin_dir, &BTreeMap::new()).unwrap_err();
        assert!(bad.contains("accent") && bad.contains("$nope"), "{bad}");
    }
}
