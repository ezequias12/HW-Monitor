//! Desktop widgets: small layered windows drawn with Direct2D.
pub mod expr;
pub mod menu;
pub mod motion;
pub mod outline;
pub mod paint;
pub mod place;
pub mod scene;
pub mod shot;
pub mod skin;
pub mod stack;
pub mod value;
pub mod wallpaper;
pub mod window;

use crate::{
    files,
    metrics::Table,
    settings::{Layer, Settings, Widget, valid_skin},
    sources::{Live, Source, Wanted},
    state::State,
};
use motion::Motion;
use paint::{Painter, Surface};
use place::Rect;
use scene::{Align, Area, Behind, CRITICAL, Figure, Font, HIGH, Rgba};
use skin::{Click, Skin};
use stack::{Cover, Stack};
use std::{
    error::Error,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};
use value::{Clock, Data, Power};
use wallpaper::Wall;
use window::{Monitor, Notice, Window};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};

/// Distance at which edges attract, in logical pixels.
const REACH: f32 = 10.;
/// Between a new widget and whatever is next to it, in logical pixels.
const GAP: f32 = 16.;
/// Least opacity while the layout is edited, so that nothing goes unnoticed.
const VISIBLE: u8 = 60;
/// Movement that turns a click into a drag, in physical pixels.
const SLACK: i32 = 4;

/// Size of a widget whose skin has never been valid.
const BROKEN: [f32; 2] = [280., 96.];
/// How often the desktop background is read again, for slideshows. Changes
/// made in Settings arrive at once.
const WALLS: Duration = Duration::from_secs(60);
/// How long the desktop stays out of sight before the widgets behind stop
/// asking for data. Going back and forth between windows would otherwise
/// start and stop music and sound every time.
const REST: Duration = Duration::from_secs(3);

struct Open {
    config: Widget,
    dir: PathBuf,
    /// The last valid version of the skin.
    skin: Option<Skin>,
    /// Why the current file is not valid.
    error: Option<String>,
    /// Files of the skin and when they were changed.
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
    window: Window,
    /// `None` until it is painted, and after a change of size or files.
    surface: Option<Surface>,
    area: Rect,
    /// Where it is shown, which differs from the configured monitor while that
    /// one is disconnected.
    monitor: String,
    /// Physical pixels per logical one, with the user's own scale included.
    scale: f32,
    figures: Vec<Figure>,
    /// What can be clicked now, in the order it is drawn.
    clicks: Vec<(Area, Click)>,
    motion: Motion,
    /// What the skin shows besides metrics.
    sources: Wanted,
    /// The window no longer matches `figures`.
    stale: bool,
}

/// One installed skin in `skins/`, with its pack and category metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Relative folder under `skins/`, such as "vercel/reloj", "fluent/reloj" or "local/mia".
    pub folder: String,
    /// Display name from `[skin]`, or the folder name when the skin is broken.
    pub name: String,
    /// Pack folder: "vercel", "fluent", "cristal", another named pack, "local" for
    /// a loose skin in `skins/local/`, "local/<pack>" for a pack inside it, or ""
    /// for top-level custom skins.
    pub pack: String,
    /// Human-readable pack title (from `pack.toml`, or capitalized folder).
    pub pack_name: String,
    /// Category label (from `[skin].category` or `pack.toml`'s `[categories]`).
    pub category: String,
}

/// Resolves a configured skin path under `root`. Legacy top-level names like
/// `"reloj"` transparently fall back to `"vercel/reloj"` when moved into the
/// Vercel pack, so existing `config.json` files never break.
pub fn canonical(root: &Path, skin: &str) -> String {
    if !skin.contains('/')
        && !root.join(skin).join(skin::FILE).is_file()
        && root.join("vercel").join(skin).join(skin::FILE).is_file()
    {
        return format!("vercel/{skin}");
    }
    skin.to_owned()
}

pub fn resolve(root: &Path, skin: &str) -> PathBuf {
    root.join(canonical(root, skin))
}

/// Size in percent of a new widget of this skin: what its pack says, or 100.
pub fn default_scale(root: &Path, folder: &str) -> u16 {
    resolve(root, folder)
        .parent()
        .and_then(skin::Pack::load)
        .and_then(|p| p.scale)
        .unwrap_or(100)
}

/// Every installed skin under `root`: top-level custom skins, named packs
/// (`skins/<pack>/<skin>`), and third-party skins under `skins/local/`.
pub fn catalog(root: &Path) -> Vec<Entry> {
    let mut entries = Vec::new();
    let Ok(top) = std::fs::read_dir(root) else {
        return entries;
    };
    let mut push_skin = |folder: String, pack: &str, pack_meta: Option<&skin::Pack>| {
        if !valid_skin(&folder) || !root.join(&folder).join(skin::FILE).is_file() {
            return;
        }
        let leaf = folder.rsplit('/').next().unwrap_or(&folder);
        let loaded = Skin::load(&root.join(&folder), &Default::default()).ok();
        let name = loaded
            .as_ref()
            .map_or_else(|| folder.clone(), |s| s.name.clone());
        let category = loaded
            .as_ref()
            .filter(|s| !s.category.is_empty())
            .map(|s| s.category.clone())
            .or_else(|| pack_meta.and_then(|p| p.categories.get(leaf)).cloned())
            .unwrap_or_default();
        let pack_name = pack_meta
            .filter(|p| !p.name.is_empty())
            .map(|p| p.name.clone())
            .unwrap_or_else(|| match pack {
                "" => "Personalizadas".into(),
                "local" => "Local".into(),
                other => {
                    let mut chars = other.trim_start_matches("local/").chars();
                    chars
                        .next()
                        .map(|c| c.to_uppercase().chain(chars).collect())
                        .unwrap_or_default()
                }
            });
        entries.push(Entry {
            folder,
            name,
            pack: pack.to_owned(),
            pack_name,
            category,
        });
    };

    for entry in top.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if path.join(skin::FILE).is_file() {
            push_skin(name, "", None);
            continue;
        }
        let pack_meta = skin::Pack::load(&path);
        let Ok(children) = std::fs::read_dir(&path) else {
            continue;
        };
        for child in children.flatten() {
            let Some(child_name) = child.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let child_path = child.path();
            if !child_path.is_dir() {
                continue;
            }
            if child_path.join(skin::FILE).is_file() {
                push_skin(format!("{name}/{child_name}"), &name, pack_meta.as_ref());
            } else if name == "local"
                && let Ok(nested) = std::fs::read_dir(&child_path)
            {
                let nested_meta = skin::Pack::load(&child_path);
                for grand in nested.flatten() {
                    let Some(grand_name) = grand.file_name().to_str().map(str::to_owned) else {
                        continue;
                    };
                    if grand.path().join(skin::FILE).is_file() {
                        push_skin(
                            format!("local/{child_name}/{grand_name}"),
                            &format!("local/{child_name}"),
                            nested_meta.as_ref(),
                        );
                    }
                }
            }
        }
    }

    let pack_rank = |pack: &str| match pack {
        "vercel" => 0,
        "fluent" => 1,
        "cristal" => 2,
        "" => 3,
        p if p == "local" || p.starts_with("local/") => 5,
        _ => 4,
    };
    entries.sort_by(|a, b| {
        pack_rank(&a.pack)
            .cmp(&pack_rank(&b.pack))
            .then_with(|| a.pack.to_lowercase().cmp(&b.pack.to_lowercase()))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.folder.to_lowercase().cmp(&b.folder.to_lowercase()))
    });
    entries
}

/// Folder and name of the installed skins. A broken skin goes by the name of its folder.
#[cfg(test)]
pub fn installed(root: &Path) -> Vec<(String, String)> {
    catalog(root)
        .into_iter()
        .map(|entry| (entry.folder, entry.name))
        .collect()
}

/// What the app has to do after `Widgets::handle`.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// A widget has a new position: see `Widgets::configs`.
    Moved,
    Menu(window::Id),
    Click(Click),
    /// Another program covers the desktop or stops covering it: see `update`.
    Covered,
}

struct Drag {
    index: usize,
    /// The widget does not follow the pointer.
    locked: bool,
    /// Pointer position when the button went down.
    from: (i32, i32),
    /// Widget position at that moment.
    origin: (i32, i32),
    moving: bool,
}

impl Open {
    fn new(config: &Widget, root: &Path) -> std::io::Result<Self> {
        let mut open = Self {
            config: config.clone(),
            dir: resolve(root, &config.skin),
            skin: None,
            error: None,
            stamps: Vec::new(),
            window: Window::new(&config.skin)?,
            surface: None,
            area: Rect::default(),
            monitor: String::new(),
            scale: 1.,
            figures: Vec::new(),
            clicks: Vec::new(),
            motion: Motion::default(),
            sources: Wanted::default(),
            stale: true,
        };
        open.load();
        Ok(open)
    }

    fn load(&mut self) {
        match Skin::load(&self.dir, &self.config.vars) {
            Ok(skin) => {
                self.sources = skin.sources();
                self.skin = Some(skin);
                self.error = None;
                // The meters may be others.
                self.motion = Motion::default();
            }
            Err(e) => self.error = Some(e),
        }
        let files = match &self.skin {
            Some(skin) => skin.files(&self.dir),
            None => vec![self.dir.join(skin::FILE)],
        };
        self.stamps = files
            .into_iter()
            .map(|file| {
                let modified = files::modified(&file);
                (file, modified)
            })
            .collect();
        self.surface = None;
        self.stale = true;
    }

    fn edited(&self) -> bool {
        self.stamps
            .iter()
            .any(|(file, stamp)| files::modified(file) != *stamp)
    }

    fn size(&self) -> [f32; 2] {
        self.skin.as_ref().map_or(BROKEN, |skin| skin.size)
    }

    /// What a click does at this point of the screen.
    fn click(&self, (x, y): (i32, i32)) -> Option<&Click> {
        let at = |v: i32, start: i32| (v - start) as f32 / self.scale;
        let (x, y) = (at(x, self.area.left), at(y, self.area.top));
        let inside = |a: &Area| x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h;
        let mut last = self.clicks.iter().rev();
        last.find(|(area, _)| inside(area)).map(|(_, click)| click)
    }

    fn clicks(&self, data: &Data) -> Vec<(Area, Click)> {
        let meters = self.skin.iter().flat_map(|s| &s.meters);
        meters
            .filter_map(|m| Some((m, m.click.clone()?)))
            .filter(|(m, _)| m.shown(data))
            .map(|(m, click)| (m.area, click))
            .collect()
    }

    fn figures(&mut self, data: &Data, editing: bool, behind: Option<&Behind>) -> Vec<Figure> {
        self.motion.begin(Instant::now());
        let mut figures = match &self.skin {
            Some(skin) => scene::build(skin, data, &mut self.motion, behind),
            None => Vec::new(),
        };
        if let Some(error) = &self.error {
            figures.extend(warning(error, &self.config.skin, self.size(), &self.skin));
        }
        if editing {
            let [w, h] = self.size();
            figures.push(Figure::Box {
                area: Area { x: 0., y: 0., w, h },
                radius: 0.,
                // Also lets the transparent parts be dragged.
                fill: Some(Rgba([255, 255, 255, 24]).into()),
                border: Some((Rgba([255; 4]).into(), 1.)),
                clip: None,
            });
        }
        figures
    }
}

/// Everything here exists only while there are widgets open.
#[derive(Default)]
pub struct Widgets {
    /// Folder with the skins.
    root: PathBuf,
    open: Vec<Open>,
    /// When the metrics were read. Curves are drawn for this moment, so that
    /// the clock does not move them.
    sampled: Option<Instant>,
    painter: Option<Painter>,
    stack: Option<Stack>,
    monitors: Vec<Monitor>,
    /// What another program hides in front of the desktop.
    cover: Option<Cover>,
    /// Since when something covers that monitor.
    covered_since: Option<Instant>,
    drag: Option<Drag>,
    /// Every widget is in sight, with its border, and can be moved.
    editing: bool,
    /// What Windows paints behind each monitor, by its name. Read only while a
    /// skin has a backdrop.
    walls: Vec<(String, Arc<Wall>)>,
    /// When `walls` was read.
    walls_read: Option<Instant>,
}

impl Widgets {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    /// A widget of this skin in the first free place of the main monitor.
    pub fn place_new(&self, folder: &str) -> Widget {
        let folder = canonical(&self.root, folder);
        let mut widget = Widget::new(&folder);
        widget.scale = default_scale(&self.root, &folder);
        let size =
            Skin::load(&resolve(&self.root, &folder), &widget.vars).map_or(BROKEN, |s| s.size);
        if let Some(monitor) = window::monitors().first() {
            let size = size
                .map(|v| (v * monitor.scale * f32::from(widget.scale) / 100.).ceil() as i32)
                .into();
            let taken: Vec<_> = self.open.iter().map(|o| o.area).collect();
            let margin = (GAP * monitor.scale) as i32;
            let at = place::free(size, &monitor.work, &taken, margin);
            (widget.anchor, widget.offset) =
                place::anchored(at, size, &monitor.work, monitor.scale);
        }
        widget
    }

    /// Metrics that the open skins show, unless they are out of sight.
    pub fn wanted(&self) -> Table<bool> {
        let mut wanted = Table::filled(false);
        let awake = self.open.iter().filter(|o| !self.asleep(o));
        let skins = awake.filter_map(|o| o.skin.as_ref());
        for metric in skins.flat_map(Skin::metrics) {
            wanted[metric] = true;
        }
        wanted
    }

    /// The same for music, sound and weather.
    pub fn sources(&self) -> Wanted {
        let open = self.open.iter().filter(|o| !self.asleep(o));
        open.map(|o| o.sources).fold(Wanted::default(), Wanted::or)
    }

    /// Another program hides it: it is neither built nor painted.
    fn hidden(&self, open: &Open) -> bool {
        !self.editing && under(open.config.layer, &open.monitor, self.cover.as_ref())
    }

    /// Hidden for a while: it does not ask for data either.
    fn asleep(&self, open: &Open) -> bool {
        self.hidden(open) && self.covered_since.is_some_and(|t| t.elapsed() >= REST)
    }

    /// Every widget has been out of sight for a while, and so has the
    /// notification area: nothing needs new metrics.
    pub fn sleeping(&self) -> bool {
        let primary = self.monitors.iter().find(|m| m.primary);
        let tray_hidden = self
            .cover
            .as_ref()
            .is_some_and(|c| c.full && primary.is_some_and(|m| m.name == c.monitor));
        tray_hidden && self.open.iter().all(|o| self.asleep(o))
    }

    pub fn editing(&self) -> bool {
        self.editing
    }

    /// Call `update` afterwards.
    pub fn set_editing(&mut self, on: bool) {
        self.editing = on && !self.is_empty();
        self.drag = None;
        self.arrange();
    }

    /// Reads a skin again even if its files look the same.
    pub fn refresh(&mut self, row: usize) {
        if let Some(open) = self.open.get_mut(row) {
            open.stamps.clear();
            open.stamps.push((open.dir.clone(), None));
            self.reload();
        }
    }

    pub fn open_menu(&self, id: window::Id) {
        let Some(open) = self.index(id).map(|i| &self.open[i]) else {
            return;
        };
        let title = open.skin.as_ref().map_or(&open.config.skin, |s| &s.name);
        match menu::build(id, title, &open.config, self.editing) {
            Ok(menu) => open.window.open_menu(menu),
            Err(e) => report(&e),
        }
    }

    /// Reads again the skins whose files changed. Returns whether any did.
    pub fn reload(&mut self) -> bool {
        let mut changed = false;
        for open in &mut self.open {
            if open.edited() {
                open.load();
                changed = true;
            }
        }
        if changed {
            if let Some(painter) = &mut self.painter {
                painter.forget();
            }
            self.arrange();
        }
        changed
    }

    /// New metrics have arrived.
    pub fn sampled(&mut self) {
        self.sampled = Some(Instant::now());
    }

    /// Opens, closes and moves windows until they match the configuration.
    pub fn sync(&mut self, configs: &[Widget]) {
        if self.open.iter().map(|o| &o.config).eq(configs) {
            return;
        }
        self.drag = None;
        if configs.is_empty() {
            *self = Self::new(std::mem::take(&mut self.root));
            return;
        }
        if self.stack.is_none() {
            self.stack = Stack::new().inspect_err(report).ok();
            self.monitors = window::monitors();
            self.set_cover(stack::cover(&self.monitors));
        }
        let mut old: Vec<_> = self.open.drain(..).map(Some).collect();
        // Keep windows whose configuration did not change (even when another
        // widget of the same skin above them is added or closed) so their ids
        // stay with them.
        let mut kept: Vec<Option<Open>> = (0..configs.len()).map(|_| None).collect();
        for (i, config) in configs.iter().enumerate() {
            if let Some(slot) = old
                .get_mut(i)
                .and_then(|slot| slot.take_if(|o| o.config == *config))
            {
                kept[i] = Some(slot);
            }
        }
        for (i, config) in configs.iter().enumerate() {
            if kept[i].is_none()
                && let Some(slot) = old
                    .iter_mut()
                    .find_map(|slot| slot.take_if(|o| o.config == *config))
            {
                kept[i] = Some(slot);
            }
        }
        for (i, config) in configs.iter().enumerate() {
            if kept[i].is_none()
                && let Some(slot) = old
                    .get_mut(i)
                    .and_then(|slot| slot.take_if(|o| o.config.skin == config.skin))
            {
                kept[i] = Some(slot);
            }
        }
        for (config, slot) in configs.iter().zip(kept) {
            let open = match slot {
                Some(mut open) => {
                    let recolored = open.config.vars != config.vars;
                    open.config = config.clone();
                    if recolored {
                        open.load();
                    }
                    open
                }
                None => match Open::new(config, &self.root) {
                    Ok(open) => open,
                    Err(e) => {
                        report(&e);
                        continue;
                    }
                },
            };
            self.open.push(open);
        }
        // Closed widgets may have left typefaces behind.
        if let Some(painter) = &mut self.painter {
            painter.forget();
        }
        self.arrange();
    }

    /// Configuration, last valid skin and current problem of each widget.
    pub fn views(&self) -> impl Iterator<Item = (&Widget, Option<&Skin>, Option<&str>)> {
        self.open
            .iter()
            .map(|o| (&o.config, o.skin.as_ref(), o.error.as_deref()))
    }

    pub fn configs(&self) -> Vec<Widget> {
        self.open.iter().map(|o| o.config.clone()).collect()
    }

    /// Puts every widget where its configuration says.
    fn arrange(&mut self) {
        for open in &mut self.open {
            let Some(monitor) = find(&self.monitors, &open.config.monitor) else {
                continue;
            };
            open.monitor.clone_from(&monitor.name);
            open.scale = monitor.scale * f32::from(open.config.scale) / 100.;
            let size = open.size().map(|v| (v * open.scale).ceil() as i32);
            let position = place::position(
                open.config.anchor,
                open.config.offset,
                size.into(),
                &monitor.work,
                monitor.scale,
            );
            let area = Rect::new(position, size.into());
            if (area.width(), area.height()) != (open.area.width(), open.area.height()) {
                open.surface = None;
            }
            open.area = area;
            open.stale = true;
            if let Some(behind) = behind(&self.walls, open) {
                scene::shift(&mut open.figures, &behind);
            }
            open.window
                .set_click_through(open.config.click_through && !self.editing);
            if let Some(stack) = &self.stack {
                let layer = if self.editing {
                    Layer::Top
                } else {
                    open.config.layer
                };
                stack.place(&open.window, layer);
            }
        }
        self.paint();
    }

    /// Recomputes every widget and repaints those that look different.
    pub fn update(&mut self, state: &State, settings: &Settings, live: &Live) {
        if self.open.is_empty() {
            return;
        }
        self.restack();
        self.build(state, settings, live, |_| true);
    }

    /// Something in sight is on its way to a new value: call `advance` soon.
    pub fn moving(&self) -> bool {
        self.open
            .iter()
            .any(|o| o.motion.moving() && !self.hidden(o))
    }

    /// Draws the next step of what is moving, and what uses this source.
    pub fn advance(
        &mut self,
        state: &State,
        settings: &Settings,
        live: &Live,
        source: Option<Source>,
    ) {
        self.build(state, settings, live, |open| {
            open.motion.moving() || source.is_some_and(|s| open.sources.has(s))
        });
    }

    fn build(
        &mut self,
        state: &State,
        settings: &Settings,
        live: &Live,
        which: impl Fn(&Open) -> bool,
    ) {
        let data = Data {
            state,
            settings,
            live,
            clock: Clock::now(),
            power: Power::now(),
            now: self.sampled.unwrap_or_else(Instant::now),
        };
        let shown: Vec<_> = self.open.iter().map(|o| !self.hidden(o)).collect();
        // Nothing in sight needs the background, which is costly to read.
        if shown.contains(&true) && self.read_walls(false) {
            self.shift_all();
        }
        let open = self.open.iter_mut().zip(shown);
        for (open, _) in open.filter(|(o, shown)| *shown && which(o)) {
            open.clicks = open.clicks(&data);
            let behind = behind(&self.walls, open);
            let figures = open.figures(&data, self.editing, behind.as_ref());
            if figures != open.figures {
                open.figures = figures;
                open.stale = true;
            }
        }
        self.paint();
    }

    fn paint(&mut self) {
        let mut failed = false;
        let hidden: Vec<_> = self.open.iter().map(|o| self.hidden(o)).collect();
        for (open, hidden) in self.open.iter_mut().zip(hidden) {
            if hidden {
                // In front of everything else, it would be drawn over the program.
                if open.config.layer == Layer::Top {
                    open.window.show(false);
                }
                continue;
            }
            if open.stale {
                let least = if self.editing { VISIBLE } else { 0 };
                let opacity = open.config.opacity.max(least);
                match draw(&mut self.painter, open, opacity) {
                    Ok(()) => open.stale = false,
                    Err(e) => {
                        report(&e);
                        failed = true;
                        continue;
                    }
                }
            }
            open.window.show(true);
        }
        if failed {
            // Start again from scratch the next time.
            self.painter = None;
            for open in &mut self.open {
                open.surface = None;
                open.stale = true;
            }
        }
    }

    /// Reads the desktop backgrounds again when a skin needs them and they are
    /// old, or always with `force`. Returns whether any changed.
    fn read_walls(&mut self, force: bool) -> bool {
        let glass = self
            .open
            .iter()
            .any(|o| o.skin.as_ref().is_some_and(Skin::glass));
        if !glass {
            let had = !self.walls.is_empty();
            self.walls.clear();
            self.walls_read = None;
            if let Some(painter) = &mut self.painter {
                painter.keep(&[]);
            }
            return had;
        }
        if !force && self.walls_read.is_some_and(|read| read.elapsed() < WALLS) {
            return false;
        }
        self.walls_read = Some(Instant::now());
        let screens: Vec<_> = self.monitors.iter().map(|m| m.full).collect();
        let names = self.monitors.iter().map(|m| m.name.clone());
        let walls: Vec<_> = names
            .zip(wallpaper::read(&screens))
            .map(|(name, wall)| {
                // The same one is kept, so that figures and caches still match.
                let old = self.walls.iter().find(|(_, old)| **old == wall);
                (
                    name,
                    old.map_or_else(|| Arc::new(wall), |(_, old)| old.clone()),
                )
            })
            .collect();
        let changed = walls != self.walls;
        self.walls = walls;
        if let Some(painter) = &mut self.painter {
            let used: Vec<_> = self.walls.iter().map(|(_, wall)| wall.clone()).collect();
            painter.keep(&used);
        }
        changed
    }

    /// Gives every backdrop what is behind its widget now.
    fn shift_all(&mut self) {
        for open in &mut self.open {
            if let Some(behind) = behind(&self.walls, open)
                && scene::shift(&mut open.figures, &behind)
            {
                open.stale = true;
            }
        }
    }

    /// Follows "show desktop" and the programs that cover it. Returns whether
    /// what is covered changed: the widgets back in sight need to be built.
    fn restack(&mut self) -> bool {
        let Some(stack) = &mut self.stack else {
            return false;
        };
        if stack.refresh() && !self.editing {
            for open in &self.open {
                if open.config.layer == Layer::Desktop {
                    stack.place(&open.window, Layer::Desktop);
                }
            }
        }
        self.set_cover(stack::cover(&self.monitors))
    }

    /// Returns whether it changed. The clock keeps running while the same
    /// monitor stays covered, as when a game leaves full screen maximised.
    fn set_cover(&mut self, cover: Option<Cover>) -> bool {
        if cover == self.cover {
            return false;
        }
        let same = |a: &Cover, b: &Cover| a.monitor == b.monitor;
        let kept = cover
            .as_ref()
            .zip(self.cover.as_ref())
            .is_some_and(|(a, b)| same(a, b));
        if cover.is_none() {
            self.covered_since = None;
        } else if !kept {
            self.covered_since = Some(Instant::now());
        }
        self.cover = cover;
        true
    }

    /// Handles the queued notices.
    pub fn handle(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        for notice in window::take() {
            match notice {
                Notice::Press(id, at) => self.press(id, at),
                Notice::Move(id, at) => self.pull(id, at),
                Notice::Release(id) => events.extend(self.release(id)),
                Notice::Menu(id, _) => events.push(Event::Menu(id)),
                Notice::Screens => {
                    self.monitors = window::monitors();
                    self.read_walls(true);
                    self.arrange();
                }
                Notice::Shell => {
                    if let Some(stack) = &mut self.stack {
                        stack.reset();
                    }
                    self.monitors = window::monitors();
                    self.read_walls(true);
                    self.arrange();
                }
                Notice::Wallpaper => {
                    if self.read_walls(true) {
                        self.shift_all();
                        self.paint();
                    }
                }
                Notice::Foreground => {
                    if self.restack() {
                        events.push(Event::Covered);
                    }
                    // Explorer is still animating when it sends the event.
                    slint::Timer::single_shot(Duration::from_millis(250), || {
                        window::push(Notice::Settled)
                    });
                }
                Notice::Settled => {
                    if self.restack() {
                        events.push(Event::Covered);
                    }
                }
            }
        }
        events
    }

    /// Where a widget is, the work area of its monitor and that monitor's
    /// physical pixels per logical one. `None` if it is not open.
    pub fn area(&self, id: window::Id) -> Option<(Rect, Rect, f32)> {
        let open = self.open.iter().find(|o| o.window.id() == id)?;
        let monitor = self.monitors.iter().find(|m| m.name == open.monitor)?;
        Some((open.area, monitor.work, monitor.scale))
    }

    #[cfg(test)]
    pub fn id(&self, row: usize) -> window::Id {
        self.open[row].window.id()
    }

    /// Position in the configuration of the widget with this window.
    pub fn index(&self, id: window::Id) -> Option<usize> {
        self.open.iter().position(|o| o.window.id() == id)
    }

    fn press(&mut self, id: window::Id, from: (i32, i32)) {
        if let Some(index) = self.index(id) {
            let Open { area, config, .. } = &self.open[index];
            self.drag = Some(Drag {
                index,
                locked: config.locked && !self.editing,
                from,
                origin: (area.left, area.top),
                moving: false,
            });
        }
    }

    fn pull(&mut self, id: window::Id, at: (i32, i32)) {
        let Some(drag) = &mut self.drag else { return };
        let index = drag.index;
        let open = &self.open[index];
        if open.window.id() != id {
            return;
        }
        let moved = (at.0 - drag.from.0, at.1 - drag.from.1);
        drag.moving |= moved.0.abs().max(moved.1.abs()) >= SLACK;
        if !drag.moving || drag.locked {
            return;
        }
        let size = (open.area.width(), open.area.height());
        let mut to = (drag.origin.0 + moved.0, drag.origin.1 + moved.1);
        // SAFETY: no pointers involved. The sign bit means that it is down.
        let free = unsafe { GetAsyncKeyState(VK_CONTROL.into()) } < 0;
        if !free && let Some(monitor) = at_point(&self.monitors, at) {
            let others: Vec<_> = (0..self.open.len())
                .filter(|i| *i != index)
                .map(|i| self.open[i].area)
                .collect();
            let reach = (REACH * monitor.scale) as i32;
            to = place::snap(to, size, &monitor.work, &others, reach);
        }
        let open = &mut self.open[index];
        open.area = Rect::new(to, size);
        let shifted =
            behind(&self.walls, open).is_some_and(|b| scene::shift(&mut open.figures, &b));
        if shifted {
            // Painting also moves it, so the glass does not lag behind.
            open.stale = true;
            self.paint();
        }
        let open = &self.open[index];
        if !shifted || open.stale {
            open.window.move_to(to);
        }
    }

    fn release(&mut self, id: window::Id) -> Option<Event> {
        let drag = self.drag.take()?;
        let open = &mut self.open[drag.index];
        if open.window.id() != id {
            return None;
        }
        if !drag.moving {
            let click = open.click(drag.from).filter(|_| !self.editing);
            return click.cloned().map(Event::Click);
        }
        if drag.locked {
            return None;
        }
        let area = open.area;
        let centre = ((area.left + area.right) / 2, (area.top + area.bottom) / 2);
        let monitor = at_point(&self.monitors, centre)?;
        let (anchor, offset) = place::anchored(
            (area.left, area.top),
            (area.width(), area.height()),
            &monitor.work,
            monitor.scale,
        );
        open.config.anchor = anchor;
        open.config.offset = offset;
        // The primary monitor is stored as such: its name may change.
        open.config.monitor = if monitor.primary {
            String::new()
        } else {
            monitor.name.clone()
        };
        self.arrange();
        Some(Event::Moved)
    }
}

fn draw(painter: &mut Option<Painter>, open: &mut Open, opacity: u8) -> Result<(), Box<dyn Error>> {
    let painter = match painter {
        Some(painter) => painter,
        None => painter.insert(Painter::new()?),
    };
    let size = (open.area.width(), open.area.height());
    let fonts = open.skin.as_ref().map_or(&[][..], |skin| &skin.fonts);
    let surface = match &mut open.surface {
        Some(surface) => surface,
        None => open.surface.insert(painter.surface(size)?),
    };
    let dirty = painter.draw(surface, open.scale, &open.figures, fonts)?;
    open.window
        .present(surface.canvas(), &open.area, opacity, dirty)?;
    Ok(())
}

/// What is behind a widget, if a background was read for its monitor.
fn behind(walls: &[(String, Arc<Wall>)], open: &Open) -> Option<Behind> {
    let (_, wall) = walls.iter().find(|(name, _)| *name == open.monitor)?;
    Some(Behind {
        wall: wall.clone(),
        origin: [
            (open.area.left - wall.monitor.left) as f32,
            (open.area.top - wall.monitor.top) as f32,
        ],
    })
}

fn report(e: &(impl std::fmt::Display + ?Sized)) {
    eprintln!("HW Monitor: widgets: {e}");
}

/// The monitor with this name, or the primary one.
fn find<'a>(monitors: &'a [Monitor], name: &str) -> Option<&'a Monitor> {
    monitors
        .iter()
        .find(|m| !name.is_empty() && m.name == name)
        .or(monitors.first())
}

/// The monitor that holds a point, or the closest one.
fn at_point(monitors: &[Monitor], (x, y): (i32, i32)) -> Option<&Monitor> {
    let outside = |low: i32, v: i32, high: i32| i64::from((low - v).max(v - high + 1).max(0));
    monitors.iter().min_by_key(|m| {
        outside(m.full.left, x, m.full.right).pow(2) + outside(m.full.top, y, m.full.bottom).pow(2)
    })
}

/// Covers a skin that never worked, or adds a strip to its last good version.
fn warning(error: &str, name: &str, [w, h]: [f32; 2], skin: &Option<Skin>) -> Vec<Figure> {
    let text = |y: f32, h: f32, text: &str, color: Rgba, wrap| Figure::Text {
        area: Area {
            x: 8.,
            y,
            w: w - 16.,
            h,
        },
        text: text.into(),
        font: Font {
            family: "Geist Mono".into(),
            size: 11.,
            weight: 400,
            italic: false,
        },
        color: color.into(),
        align: Align::Start,
        valign: Align::Start,
        wrap,
    };
    let back = |y: f32, border| Figure::Box {
        area: Area {
            x: 0.,
            y,
            w,
            h: h - y,
        },
        radius: 0.,
        fill: Some(Rgba([20, 20, 20, 240]).into()),
        border,
        clip: None,
    };
    if skin.is_some() {
        let y = (h - 20.).max(0.);
        vec![back(y, None), text(y + 3., 16., error, HIGH, false)]
    } else {
        vec![
            back(0., Some((CRITICAL.into(), 1.))),
            text(8., 16., name, CRITICAL, false),
            text(26., h - 32., error, Rgba([255; 4]), true),
        ]
    }
}

/// A widget of this layer and monitor is out of sight behind `cover`. A
/// maximised window leaves topmost widgets in sight, and normal ones that
/// were raised over it.
fn under(layer: Layer, monitor: &str, cover: Option<&Cover>) -> bool {
    cover.is_some_and(|c| {
        c.monitor == monitor && (c.full || matches!(layer, Layer::Desktop | Layer::Bottom))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_finds_the_last_meter_under_it() {
        let dir = tempfile::tempdir().unwrap();
        let skin = dir.path().join("a");
        std::fs::create_dir(&skin).unwrap();
        let meter = |at: &str, click: &str| {
            format!("[[meter]]\ntype='box'\nfill='#fff'\nat={at}\nsize=[20,20]\nclick='{click}'\n")
        };
        let head = "[skin]\nformat=1\nname='a'\nsize=[50,50]\n";
        let (first, second) = (meter("[0,0]", "panel"), meter("[10,0]", "https://a.b"));
        let hidden = meter("[0,0]", "play") + "show='0'\n";
        let text = format!("{head}{first}{second}{hidden}");
        std::fs::write(skin.join(skin::FILE), text).unwrap();
        let mut open = Open::new(&Widget::new("a"), dir.path()).unwrap();
        (open.scale, open.area) = (2., Rect::new((100, 100), (100, 100)));
        open.clicks = open.clicks(&Data {
            state: &State::new(),
            settings: &Settings::default(),
            live: &Live::default(),
            clock: Clock::now(),
            power: Power::default(),
            now: Instant::now(),
        });
        assert_eq!(open.click((119, 100)), Some(&Click::Panel));
        let web = Click::Web("https://a.b".into());
        assert_eq!(open.click((121, 139)), Some(&web));
        assert_eq!(open.click((121, 141)), None);
    }

    fn monitor(name: &str, left: i32, primary: bool) -> Monitor {
        Monitor {
            name: name.into(),
            primary,
            full: Rect::new((left, 0), (1920, 1080)),
            work: Rect::new((left, 0), (1920, 1040)),
            scale: 1.,
        }
    }

    #[test]
    fn a_missing_monitor_falls_back_to_the_primary_one() {
        let list = [monitor("A", 0, true), monitor("B", 1920, false)];
        assert_eq!(find(&list, "B").unwrap().name, "B");
        assert_eq!(find(&list, "C").unwrap().name, "A");
        assert_eq!(find(&list, "").unwrap().name, "A");
        assert_eq!(at_point(&list, (2000, 5)).unwrap().name, "B");
        assert_eq!(at_point(&list, (1919, 5)).unwrap().name, "A");
        assert_eq!(at_point(&list, (-50, -50)).unwrap().name, "A");
    }

    #[test]
    fn catalog_puts_the_bundled_packs_first_and_resolves_legacy_vercel_paths() {
        let root = tempfile::tempdir().unwrap();
        let write = |rel: &str, text: &str| {
            let p = root.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write(
            "vercel/pack.toml",
            "[pack]\nname = \"Vercel\"\n[categories]\nreloj = \"Reloj\"\n",
        );
        write(
            "vercel/reloj/skin.toml",
            "[skin]\nformat = 1\nname = \"Reloj\"\nsize = [100, 50]\n",
        );
        let clock =
            "[skin]\nformat = 1\nname = \"Reloj\"\ncategory = \"Reloj\"\nsize = [100, 50]\n";
        write("fluent/reloj/skin.toml", clock);
        write("cristal/reloj/skin.toml", clock);
        write(
            "mio/skin.toml",
            "[skin]\nformat = 1\nname = \"Mío\"\nsize = [100, 50]\n",
        );
        let list = catalog(root.path());
        let packs: Vec<_> = list
            .iter()
            .map(|e| (e.pack.as_str(), e.category.as_str()))
            .collect();
        assert_eq!(
            packs,
            [
                ("vercel", "Reloj"),
                ("fluent", "Reloj"),
                ("cristal", "Reloj"),
                ("", "")
            ]
        );
        assert_eq!(canonical(root.path(), "reloj"), "vercel/reloj");
        assert_eq!(canonical(root.path(), "fluent/reloj"), "fluent/reloj");
    }

    #[test]
    fn local_packs_stay_together_with_their_own_name() {
        let root = tempfile::tempdir().unwrap();
        let write = |rel: &str, text: &str| {
            let p = root.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let skin =
            |name: &str| format!("[skin]\nformat = 1\nname = \"{name}\"\nsize = [100, 50]\n");
        write("local/slate/pack.toml", "[pack]\nname = \"Slate\"\n");
        write("local/slate/reloj/skin.toml", &skin("Reloj"));
        write("local/slate/cpu/skin.toml", &skin("CPU"));
        write("local/huffdee/barra/skin.toml", &skin("Barra"));
        write("local/huffdee/vertical/skin.toml", &skin("Vertical"));
        write("local/suelta/skin.toml", &skin("Suelta"));
        let list = catalog(root.path());
        let packs: Vec<_> = list
            .iter()
            .map(|e| (e.pack.as_str(), e.pack_name.as_str(), e.name.as_str()))
            .collect();
        assert_eq!(
            packs,
            [
                ("local", "Local", "Suelta"),
                ("local/huffdee", "Huffdee", "Barra"),
                ("local/huffdee", "Huffdee", "Vertical"),
                ("local/slate", "Slate", "CPU"),
                ("local/slate", "Slate", "Reloj"),
            ]
        );
    }

    #[test]
    fn a_maximised_window_hides_the_bottom_layers_and_full_screen_all() {
        let cover = |full| {
            Some(Cover {
                monitor: "A".into(),
                full,
            })
        };
        for layer in [Layer::Desktop, Layer::Bottom] {
            assert!(under(layer, "A", cover(false).as_ref()), "{layer:?}");
        }
        for layer in [Layer::Normal, Layer::Top] {
            assert!(!under(layer, "A", cover(false).as_ref()), "{layer:?}");
            assert!(under(layer, "A", cover(true).as_ref()), "{layer:?}");
        }
        assert!(!under(Layer::Desktop, "B", cover(true).as_ref()));
        assert!(!under(Layer::Desktop, "A", None));
    }

    #[test]
    fn widgets_behind_another_program_stop_asking_for_data_after_a_while() {
        use crate::metrics::Metric;
        let dir = tempfile::tempdir().unwrap();
        let skin = dir.path().join("a");
        std::fs::create_dir(&skin).unwrap();
        let text = "[skin]\nformat=1\nname='a'\nsize=[50,50]\n\
                    [[meter]]\ntype='text'\nat=[0,0]\ntext='{cpu.load} {music.title}'\n";
        std::fs::write(skin.join(skin::FILE), text).unwrap();
        let open = |layer| {
            let mut config = Widget::new("a");
            config.layer = layer;
            let mut open = Open::new(&config, dir.path()).unwrap();
            open.monitor = "A".into();
            open
        };
        let mut widgets = Widgets {
            open: vec![open(Layer::Desktop), open(Layer::Top)],
            monitors: vec![monitor("A", 0, true), monitor("B", 1920, false)],
            ..Widgets::default()
        };
        let cover = |monitor: &str, full| {
            Some(Cover {
                monitor: monitor.into(),
                full,
            })
        };
        let none = Table::filled(false);
        let asks = |w: &Widgets| w.wanted()[Metric::CpuLoad] && w.sources().music;
        let rest = |w: &mut Widgets| w.covered_since = Some(Instant::now() - REST);
        assert!(asks(&widgets));

        // A maximised window leaves the topmost widget in sight.
        assert!(widgets.set_cover(cover("A", false)));
        assert!(widgets.hidden(&widgets.open[0]) && !widgets.hidden(&widgets.open[1]));
        assert!(!widgets.asleep(&widgets.open[0]), "too soon");
        rest(&mut widgets);
        assert!(widgets.asleep(&widgets.open[0]) && asks(&widgets));
        assert!(!widgets.sleeping());

        // Going full screen on the same monitor does not start the wait again.
        assert!(widgets.set_cover(cover("A", true)));
        assert!(widgets.wanted() == none && !widgets.sources().music);
        assert!(widgets.sleeping());
        widgets.editing = true;
        assert!(asks(&widgets) && !widgets.sleeping());
        widgets.editing = false;

        // Another monitor does.
        widgets.set_cover(cover("B", true));
        assert!(!widgets.hidden(&widgets.open[0]) && asks(&widgets));
        widgets.set_cover(cover("A", true));
        assert!(widgets.hidden(&widgets.open[1]) && !widgets.asleep(&widgets.open[1]));
        assert!(!widgets.set_cover(cover("A", true)));
        widgets.set_cover(None);
        assert!(widgets.covered_since.is_none() && asks(&widgets));

        // Full screen on another monitor leaves the notification area in sight.
        for open in &mut widgets.open {
            open.monitor = "B".into();
        }
        widgets.set_cover(cover("B", true));
        rest(&mut widgets);
        assert!(widgets.wanted() == none && !widgets.sleeping());
    }

    #[test]
    fn new_widgets_take_the_size_of_their_pack() {
        let root = tempfile::tempdir().unwrap();
        let write = |rel: &str, text: &str| {
            let p = root.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let skin =
            |name: &str| format!("[skin]\nformat = 1\nname = \"{name}\"\nsize = [100, 50]\n");
        write("p/pack.toml", "[pack]\nname = \"P\"\nscale = 75\n");
        write("p/a/skin.toml", &skin("A"));
        write("q/b/skin.toml", &skin("B"));
        assert_eq!(default_scale(root.path(), "p/a"), 75);
        assert_eq!(default_scale(root.path(), "q/b"), 100);
        assert_eq!(default_scale(root.path(), "nada"), 100);
    }
}
