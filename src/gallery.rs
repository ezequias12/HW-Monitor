//! The Widgets section of the settings: what it shows and what it changes.
use crate::{
    CompareRow, PackTab, SkinView, VarView, WidgetView,
    settings::{Layer, MAX_WIDGETS, OPACITY, SCALE, Widget},
    widgets::{
        self,
        paint::Painter,
        shot,
        skin::{self, Skin, Var},
    },
};
use slint::{Color, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{collections::BTreeMap, path::Path, rc::Rc};

/// Longest text that a variable admits from the settings.
const MAX_TEXT: usize = 200;

/// Room for a preview in its card, in logical pixels.
const PREVIEW: (f32, f32) = (212., 114.);

/// A skin card drawn away from the UI thread: a `slint::Image` cannot cross
/// threads, so the preview travels as pixels until `view` makes the image.
#[derive(Default)]
pub struct Card {
    folder: String,
    name: String,
    pack: String,
    pack_name: String,
    category: String,
    credit: String,
    description: String,
    source: String,
    error: String,
    themed: bool,
    pixels: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

impl Card {
    pub fn view(self) -> SkinView {
        SkinView {
            folder: self.folder.into(),
            name: self.name.into(),
            pack: self.pack.into(),
            pack_name: self.pack_name.into(),
            category: self.category.into(),
            credit: self.credit.into(),
            description: self.description.into(),
            source: self.source.into(),
            error: self.error.into(),
            themed: self.themed,
            preview: self.pixels.map(Image::from_rgba8).unwrap_or_default(),
            open: 0,
        }
    }
}

/// Every installed skin with its preview for a screen of this scale, forcing
/// `"dark"` or `"light"` on packs that support themes, handed to `out` in
/// batches of `batch` (the last call has `done`). `open` is left at zero: see
/// `count_open`. Safe to run on any thread.
pub fn cards(
    root: &Path,
    dpi: f32,
    preview_theme: &str,
    batch: usize,
    mut out: impl FnMut(Vec<Card>, bool),
) {
    let list = widgets::catalog(root);
    let vars = if matches!(preview_theme, "dark" | "light") {
        BTreeMap::from([("theme".into(), preview_theme.into())])
    } else {
        BTreeMap::new()
    };
    // Creating it is expensive, so the whole list shares one.
    let mut painter = Painter::new().map_err(|e| e.to_string());
    let mut card = |entry: widgets::Entry| {
        let drawn = match &mut painter {
            Ok(painter) => {
                shot::preview_pixels(painter, &root.join(&entry.folder), PREVIEW, dpi, &vars)
                    .map_err(|e| e.to_string())
            }
            Err(e) => Err(e.clone()),
        };
        let card = Card {
            folder: entry.folder,
            name: entry.name,
            pack: entry.pack,
            pack_name: entry.pack_name,
            category: entry.category,
            ..Default::default()
        };
        match drawn {
            Ok((skin, pixels)) => Card {
                credit: credit(&skin),
                description: skin.description,
                source: skin.source,
                themed: skin.themed,
                pixels: Some(pixels),
                ..card
            },
            Err(error) => Card { error, ..card },
        }
    };
    let batch = batch.max(1);
    let mut ready = Vec::new();
    let total = list.len();
    for (i, entry) in list.into_iter().enumerate() {
        ready.push(card(entry));
        if ready.len() >= batch && i + 1 < total {
            out(std::mem::take(&mut ready), false);
        }
    }
    out(ready, true);
}

/// Every installed skin with its preview, drawn on this thread.
#[cfg(test)]
pub fn skins(root: &Path, dpi: f32, preview_theme: &str) -> Vec<SkinView> {
    let mut all = Vec::new();
    cards(root, dpi, preview_theme, usize::MAX, |batch, _| {
        all.extend(batch.into_iter().map(Card::view));
    });
    all
}

/// The packs with a fixed tab of their own in the Widgets section.
const BUNDLED: &[&str] = &["vercel", "fluent", "cristal"];

/// Filter id of the top-level custom skins, whose pack is "".
const CUSTOM: &str = "custom";

/// Keeps only the skins matching `filter` (`"all"`, `"vercel"`, `"local/slate"`,
/// `"custom"`...).
pub fn filter_pack(all: &[SkinView], filter: &str) -> Vec<SkinView> {
    if filter.is_empty() || filter == "all" || filter == "compare" {
        return all.to_vec();
    }
    let pack = if filter == CUSTOM { "" } else { filter };
    all.iter()
        .filter(|s| s.pack.as_str() == pack)
        .cloned()
        .collect()
}

/// One tab for each pack without a fixed one (custom skins and the packs in
/// `skins/local/`), in the order of the list. The width fits the label in the
/// monospaced font of the panel.
pub fn more_packs(all: &[SkinView]) -> Vec<PackTab> {
    let mut tabs: Vec<PackTab> = Vec::new();
    for skin in all {
        if BUNDLED.contains(&skin.pack.as_str()) {
            continue;
        }
        let id = if skin.pack.is_empty() {
            CUSTOM
        } else {
            skin.pack.as_str()
        };
        if tabs.iter().any(|t| t.id == id) {
            continue;
        }
        let label = if skin.pack_name.is_empty() {
            id
        } else {
            skin.pack_name.as_str()
        };
        let chars = label.chars().count() as f32;
        tabs.push(PackTab {
            id: id.into(),
            label: label.into(),
            width: (chars * 8. + 28.).max(64.),
        });
    }
    tabs
}

/// Lines up the widgets of the bundled packs by category, side by side.
pub fn comparison(all: &[SkinView]) -> Vec<CompareRow> {
    const ORDER: &[&str] = &[
        "Reloj",
        "Sistema",
        "Red",
        "Multimedia",
        "Clima",
        "Calendario",
        "Almacenamiento",
        "Batería",
    ];
    let bundled = |s: &SkinView| BUNDLED.contains(&s.pack.as_str());
    let mut categories: Vec<String> = Vec::new();
    for &cat in ORDER {
        if all.iter().any(|s| bundled(s) && s.category.as_str() == cat) {
            categories.push(cat.into());
        }
    }
    for s in all {
        if bundled(s) {
            let cat = if s.category.is_empty() {
                "Otros"
            } else {
                s.category.as_str()
            };
            if !categories.iter().any(|c| c == cat) {
                categories.push(cat.into());
            }
        }
    }
    categories
        .into_iter()
        .map(|category| {
            let pick = |pack: &str| {
                let items: Vec<_> = all
                    .iter()
                    .filter(|s| {
                        let cat = if s.category.is_empty() {
                            "Otros"
                        } else {
                            s.category.as_str()
                        };
                        s.pack.as_str() == pack && cat == category
                    })
                    .cloned()
                    .collect();
                ModelRc::new(VecModel::from(items))
            };
            CompareRow {
                vercel: pick("vercel"),
                fluent: pick("fluent"),
                cristal: pick("cristal"),
                category: category.into(),
            }
        })
        .collect()
}

fn credit(skin: &Skin) -> String {
    let mut known = vec![skin.author.as_str(), skin.license.as_str()];
    known.retain(|s| !s.is_empty());
    known.join(" · ")
}

/// Updates how many widgets are open with each skin.
pub fn count_open(root: Option<&Path>, skins: &VecModel<SkinView>, widgets: &[Widget]) {
    for (i, mut row) in skins.iter().enumerate() {
        let open = widgets
            .iter()
            .filter(|w| {
                row.folder == w.skin
                    || root.is_some_and(|dir| row.folder == widgets::canonical(dir, &w.skin))
            })
            .count() as i32;
        if row.open != open {
            row.open = open;
            skins.set_row_data(i, row);
        }
    }
}

/// Rows that are updated in place, so that a field keeps the focus while
/// something else changes.
#[derive(Default)]
pub struct Rows {
    vars: Vec<Rc<VecModel<VarView>>>,
    pub model: Rc<VecModel<WidgetView>>,
}

impl Rows {
    pub fn update<'a>(
        &mut self,
        open: impl Iterator<Item = (&'a Widget, Option<&'a Skin>, Option<&'a str>)>,
    ) {
        let mut count = 0;
        for (i, (widget, skin, error)) in open.enumerate() {
            if i == self.vars.len() {
                self.vars.push(Rc::default());
            }
            let vars = skin.map_or(&[][..], |s| &s.vars);
            replace(&self.vars[i], vars.iter().map(variable).collect());
            let row = WidgetView {
                title: skin.map_or(&widget.skin, |s| &s.name).into(),
                error: error.unwrap_or_default().into(),
                layer: widget.layer as i32,
                opacity: widget.opacity.into(),
                scale: widget.scale.into(),
                locked: widget.locked,
                click_through: widget.click_through,
                vars: self.vars[i].clone().into(),
            };
            if i == self.model.row_count() {
                self.model.push(row);
            } else if self.model.row_data(i).as_ref() != Some(&row) {
                self.model.set_row_data(i, row);
            }
            count = i + 1;
        }
        self.vars.truncate(count);
        while self.model.row_count() > count {
            self.model.remove(count);
        }
    }
}

/// Changes only the rows that are different.
fn replace<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() != rows.len() {
        model.set_vec(rows);
        return;
    }
    for (i, row) in rows.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
    }
}

fn variable(var: &Var) -> VarView {
    let color = skin::color(&var.value);
    let [r, g, b, a] = color.map_or([0; 4], |c| c.0);
    VarView {
        name: var.name.as_str().into(),
        label: var.label.as_str().into(),
        value: var.value.as_str().into(),
        is_color: skin::color(&var.default).is_some(),
        swatch: Color::from_argb_u8(a, r, g, b),
        changed: var.value != var.default,
    }
}

/// Applies one option of the screen to the widget in that row.
pub fn edit(list: &mut Vec<Widget>, row: usize, option: &str, value: i32) {
    let count = list.len();
    let Some(widget) = list.get_mut(row) else {
        return;
    };
    let step = |now: i32, low: i32, high: i32| now.saturating_add(value).clamp(low, high);
    match option {
        "layer" => {
            if let Some(&layer) = Layer::ALL.get(value as usize) {
                widget.layer = layer;
            }
        }
        "opacity" => {
            let (low, high) = OPACITY.into_inner();
            widget.opacity = step(widget.opacity.into(), low.into(), high.into()) as u8;
        }
        "scale" => {
            let (low, high) = SCALE.into_inner();
            widget.scale = step(widget.scale.into(), low.into(), high.into()) as u16;
        }
        "locked" => widget.locked = value != 0,
        "click-through" => widget.click_through = value != 0,
        "restore" => widget.vars.clear(),
        "copy" if count < MAX_WIDGETS => {
            let mut copy = widget.clone();
            // Away from the anchor, so that it does not hide the original.
            copy.offset = copy.offset.map(|v| v + 24);
            list.insert(row + 1, copy);
        }
        "close" => {
            list.remove(row);
        }
        _ => {}
    }
}

/// Gives a variable its new value. Going back to the one in the skin forgets
/// it, so that later editions of the skin show.
pub fn set_variable(vars: &mut BTreeMap<String, String>, var: &Var, value: &str) {
    let value = value.trim();
    let fits = match skin::color(&var.default) {
        Some(_) => skin::color(value).is_some(),
        None => value.chars().count() <= MAX_TEXT && !value.contains(char::is_control),
    };
    if !fits {
        return;
    }
    if value == var.default {
        vars.remove(&var.name);
    } else {
        vars.insert(var.name.clone(), value.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_stay_within_their_limits() {
        let mut list = vec![Widget::new("a"), Widget::new("b")];
        edit(&mut list, 1, "opacity", -500);
        edit(&mut list, 1, "scale", 5000);
        edit(&mut list, 1, "layer", 3);
        edit(&mut list, 1, "layer", 4);
        edit(&mut list, 1, "layer", -1);
        edit(&mut list, 1, "locked", 1);
        edit(&mut list, 9, "close", 0);
        assert_eq!((list[1].opacity, list[1].scale), (10, 300));
        assert_eq!((list[1].layer, list[1].locked), (Layer::Top, true));
        assert_eq!(list[0], Widget::new("a"));
        edit(&mut list, 1, "copy", 0);
        assert_eq!(list[2].offset, [48, 48]);
        edit(&mut list, 0, "close", 0);
        assert_eq!(list.len(), 2);
        for _ in 0..50 {
            edit(&mut list, 0, "copy", 0);
        }
        assert_eq!(list.len(), MAX_WIDGETS);
    }

    #[test]
    fn variables_keep_only_valid_changes() {
        let var = |default: &str| Var {
            name: "v".into(),
            label: "V".into(),
            default: default.into(),
            value: default.into(),
        };
        let mut vars = BTreeMap::new();
        set_variable(&mut vars, &var("#fff"), "rojo");
        assert!(vars.is_empty());
        set_variable(&mut vars, &var("#fff"), " #f00 ");
        assert_eq!(vars["v"], "#f00");
        set_variable(&mut vars, &var("#fff"), "#fff");
        assert!(vars.is_empty());
        set_variable(&mut vars, &var("Hola"), "Chau");
        assert_eq!(vars["v"], "Chau");
        set_variable(&mut vars, &var("Hola"), &"x".repeat(201));
        assert_eq!(vars["v"], "Chau");
    }

    #[test]
    fn rows_are_updated_in_place() {
        let mut rows = Rows::default();
        let (a, mut b) = (Widget::new("a"), Widget::new("b"));
        rows.update([(&a, None, None), (&b, None, Some("falla"))].into_iter());
        let model = rows.model.clone();
        assert_eq!(model.row_data(1).unwrap().error, "falla");
        b.opacity = 40;
        rows.update([(&b, None, None)].into_iter());
        assert_eq!(model.row_count(), 1);
        assert_eq!(model.row_data(0).unwrap().opacity, 40);
    }

    #[test]
    fn skins_have_a_preview_or_an_error() {
        let root = tempfile::tempdir().unwrap();
        let add = |folder: &str, text: &str| {
            let dir = root.path().join(folder);
            std::fs::create_dir(&dir).unwrap();
            std::fs::write(dir.join("skin.toml"), text).unwrap();
        };
        assert!(skins(root.path(), 1., "").is_empty());
        add("rota", "[skin");
        add(
            "mio",
            "[skin]\nformat = 1\nname = \"Mío\"\nauthor = \"Ana\"\nlicense = \"MIT\"\nsize = [50, 20]\n\
             [[meter]]\ntype = \"text\"\ntext = \"Hola\"\n",
        );
        let list = skins(root.path(), 2., "");
        assert_eq!(list.len(), 2);
        let (good, broken) = (&list[0], &list[1]);
        assert_eq!((good.folder.as_str(), good.name.as_str()), ("mio", "Mío"));
        assert_eq!(
            (good.credit.as_str(), good.error.as_str()),
            ("Ana · MIT", "")
        );
        assert_eq!(good.preview.size().width, 100);
        assert_eq!(broken.name, "rota");
        assert!(broken.error.contains("skin.toml"), "{}", broken.error);
        assert_eq!(broken.preview.size().width, 0);
    }

    #[test]
    fn open_counts_follow_the_widgets() {
        let skin = |folder: &str| SkinView {
            folder: folder.into(),
            ..Default::default()
        };
        let model = VecModel::from(vec![skin("a"), skin("b")]);
        let counts = || model.iter().map(|s| s.open).collect::<Vec<_>>();
        count_open(None, &model, &[Widget::new("a"), Widget::new("a")]);
        assert_eq!(counts(), [2, 0]);
        count_open(None, &model, &[Widget::new("b")]);
        assert_eq!(counts(), [0, 1]);
    }

    #[test]
    fn other_packs_get_a_tab_each_and_filter_their_skins() {
        let mk = |folder: &str, pack: &str, pack_name: &str| SkinView {
            folder: folder.into(),
            pack: pack.into(),
            pack_name: pack_name.into(),
            ..Default::default()
        };
        let all = vec![
            mk("vercel/reloj", "vercel", "Vercel"),
            mk("mio", "", "Personalizadas"),
            mk("local/suelta", "local", "Local"),
            mk("local/huffdee/barra", "local/huffdee", "Huffdee"),
            mk("local/huffdee/vertical", "local/huffdee", "Huffdee"),
            mk(
                "local/everything-ui/reloj",
                "local/everything-ui",
                "EveryThing-UI",
            ),
        ];
        let tabs: Vec<_> = more_packs(&all)
            .iter()
            .map(|t| (t.id.to_string(), t.label.to_string(), t.width))
            .collect();
        assert_eq!(
            tabs,
            [
                ("custom".into(), "Personalizadas".into(), 140.),
                ("local".into(), "Local".into(), 68.),
                ("local/huffdee".into(), "Huffdee".into(), 84.),
                ("local/everything-ui".into(), "EveryThing-UI".into(), 132.),
            ]
        );
        assert_eq!(filter_pack(&all, "local/huffdee").len(), 2);
        assert_eq!(filter_pack(&all, "custom")[0].folder, "mio");
        assert_eq!(filter_pack(&all, "local").len(), 1);
        assert!(more_packs(&all[..1]).is_empty());
    }

    #[test]
    fn comparison_lines_up_the_three_packs_by_category() {
        let mk = |folder: &str, pack: &str, category: &str| SkinView {
            folder: folder.into(),
            pack: pack.into(),
            category: category.into(),
            ..Default::default()
        };
        let all = vec![
            mk("vercel/reloj", "vercel", "Reloj"),
            mk("fluent/reloj", "fluent", "Reloj"),
            mk("cristal/reloj", "cristal", "Reloj"),
            mk("fluent/bateria", "fluent", "Batería"),
            mk("cristal/clima", "cristal", "Clima"),
            mk("local/custom", "local", "Otros"),
        ];
        assert_eq!(filter_pack(&all, "vercel").len(), 1);
        assert_eq!(filter_pack(&all, "fluent").len(), 2);
        assert_eq!(filter_pack(&all, "cristal").len(), 2);
        let rows = comparison(&all);
        let counts = |row: &CompareRow| {
            let packs = [&row.vercel, &row.fluent, &row.cristal];
            (row.category.to_string(), packs.map(|p| p.row_count()))
        };
        let rows: Vec<_> = rows.iter().map(counts).collect();
        assert_eq!(
            rows,
            [
                ("Reloj".into(), [1, 1, 1]),
                ("Clima".into(), [0, 0, 1]),
                ("Batería".into(), [0, 1, 0]),
            ]
        );
    }
}
