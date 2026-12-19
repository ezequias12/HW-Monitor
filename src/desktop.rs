//! Everything that lives on the event-loop thread: panel, popup and tray.
use crate::{
    About, CompareRow, Panel, Preferences, QuickOptions, SkinView, Toggle, ToggleGroup, files,
    gallery,
    instance::Instance,
    metrics::{Metric, Reading, Section, Table},
    popup::{self, Hover},
    quick::Quick,
    sensors::INTEL_ABSENT,
    settings::{self, INTERVALS, Level, MAX_WIDGETS, Settings},
    shell,
    sources::{Source, Sources},
    startup,
    tray::{SkinItem, Tray, WidgetMenu},
    update,
    view::{self, Sections},
    widgets::{self, Event, Widgets, skin::Click, value::Clock, window},
    worker::{self, Request, Shared},
};
use slint::{
    ComponentHandle, ModelRc, PhysicalPosition, PhysicalSize, Timer, TimerMode, VecModel,
    winit_030::{WinitWindowAccessor, winit::window::ResizeDirection},
};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::mpsc::Sender,
    time::{Duration, Instant, SystemTime},
};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};

/// Between two looks for a new version.
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn on_ui(f: impl FnOnce(&mut App)) {
    APP.with_borrow_mut(|app| {
        if let Some(app) = app {
            f(app);
        }
    });
}

/// Queues an action from any thread or callback.
pub fn post(action: &str) {
    let action = action.to_owned();
    let _ = slint::invoke_from_event_loop(move || on_ui(|app| app.action(&action)));
}

/// Called by the worker after every sample.
pub fn tick() {
    let _ = slint::invoke_from_event_loop(|| on_ui(App::sampled));
}

/// Called by the widget windows when they have queued something.
pub fn widgets() {
    let _ = slint::invoke_from_event_loop(|| on_ui(App::widgets_changed));
}

/// Called by the thread of a source when it has new data.
pub fn live(source: Source) {
    let _ = slint::invoke_from_event_loop(move || {
        on_ui(|app| {
            let live = app.sources.read();
            let (state, settings) = (app.state.lock(), &app.settings);
            app.widgets.advance(&state, settings, &live, Some(source));
            drop(state);
            animate(&app.widgets, &app.frame);
        })
    });
}

/// Called when there is news about the new version.
pub fn updated(state: update::State) {
    let _ = slint::invoke_from_event_loop(move || {
        on_ui(|app| {
            app.update = state;
            app.show_settings();
            app.refresh();
        })
    });
}

/// Runs something while the app is borrowed, as Windows does when it calls a
/// window procedure from inside one of our own calls.
#[cfg(test)]
pub fn while_borrowed(f: impl FnOnce()) {
    APP.with_borrow_mut(|_| f());
}

struct Open {
    ui: Panel,
    sections: Sections,
    widgets: gallery::Rows,
    /// All installed skins (filtered into `skins` by `pack_filter`).
    all_skins: Vec<SkinView>,
    /// Empty unless the Widgets section is on screen.
    skins: Rc<VecModel<SkinView>>,
    comparison: Rc<VecModel<CompareRow>>,
    preview_theme: String,
    pack_filter: String,
    /// Previews already drawn while a request is still coming in.
    arriving: Vec<SkinView>,
}

struct App {
    config: PathBuf,
    /// When `config` was last read or written by the app.
    stamp: Option<SystemTime>,
    settings: Settings,
    /// Last configuration problem, shown in the panel.
    error: Option<String>,
    state: Shared,
    worker: Sender<Request>,
    tray: Option<Tray>,
    panel: Option<Open>,
    quick: Option<Quick>,
    /// Number of the last request of skin previews: an older batch is dropped.
    previews: u64,
    widgets: Widgets,
    /// Music, sound and weather.
    sources: Sources,
    /// Metrics last requested for the widgets.
    demand: Table<bool>,
    /// Fires at every second while there are widgets: clocks advance and
    /// edited skins are read again even if the sampling is slower or paused.
    second: Timer,
    /// Next step of what is gliding in a widget.
    frame: Timer,
    hover: Option<Hover>,
    hover_timer: Timer,
    /// A click closes the popup until the pointer leaves the icon.
    dismissed: bool,
    paused: bool,
    /// The worker is not sampling because nothing that shows metrics is in sight.
    asleep: bool,
    update: update::State,
    /// When a new version was last looked for without being asked.
    looked: Option<Instant>,
    level: Level,
    candidate: Level,
}

impl App {
    fn new(config: PathBuf, settings: Settings, worker: Sender<Request>, state: Shared) -> Self {
        Self {
            stamp: files::modified(&config),
            settings,
            error: None,
            state,
            worker,
            tray: None,
            panel: None,
            quick: None,
            previews: 0,
            widgets: Widgets::new(config.with_file_name("skins")),
            sources: Sources::new(config.with_file_name("weather.json")),
            demand: Table::filled(false),
            second: Timer::default(),
            frame: Timer::default(),
            hover: None,
            hover_timer: Timer::default(),
            dismissed: false,
            paused: false,
            asleep: false,
            update: Default::default(),
            looked: None,
            level: Level::None,
            candidate: Level::None,
            config,
        }
    }

    fn sampled(&mut self) {
        self.reload();
        let level = view::tray_level(&self.state.lock().readings, &self.settings);
        // Two equal samples in a row, so a one-off spike does not blink.
        if level == self.candidate {
            self.level = level;
        }
        self.candidate = level;
        self.widgets.sampled();
        if self.settings.check_updates && self.looked.is_none_or(|at| at.elapsed() > DAY) {
            self.looked = Some(Instant::now());
            // Otherwise it would install the one that was already found.
            if !matches!(self.update, update::State::Available(_)) {
                self.action("update");
            }
        }
        self.refresh();
    }

    /// Repaints whatever is visible from the current state.
    fn refresh(&mut self) {
        if let Some(tray) = &mut self.tray {
            let level = if self.settings.dynamic_icon {
                self.level
            } else {
                Level::None
            };
            tray.update(level, self.paused);
        }
        let state = self.state.lock();
        self.widgets
            .update(&state, &self.settings, &self.sources.read());
        if let Some(hover) = &mut self.hover {
            hover.update(&state, &self.settings, self.paused);
        }
        animate(&self.widgets, &self.frame);
        if let Some(Open { ui, sections, .. }) = &mut self.panel
            && !ui.window().is_minimized()
        {
            sections.update(&state, &self.settings, |p| p.panel);
            ui.set_paused(self.paused);
            // No ARM computer has one, so there is nothing to check.
            let absent = cfg!(target_arch = "x86_64")
                && state.readings[Metric::IgpuLoad] == Reading::missing(INTEL_ABSENT);
            ui.set_warning(match &self.error {
                Some(e) => e.into(),
                None if absent => INTEL_ABSENT.into(),
                None => self.update.notice().unwrap_or_default().into(),
            });
        }
    }

    /// Picks up changes made to `config.json` by hand. A broken file is reported
    /// and a deleted one is ignored: the current settings stay in both cases.
    fn reload(&mut self) {
        let stamp = files::modified(&self.config);
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        self.error = None;
        if stamp.is_none() {
            return;
        }
        match Settings::load(&self.config) {
            Err(e) => self.error = Some(e),
            Ok(next) if next != self.settings => {
                if next.start_with_windows != self.settings.start_with_windows
                    && let Err(e) = startup::set(next.start_with_windows)
                {
                    self.error = Some(startup_error(e));
                }
                self.settings = next;
                self.apply();
            }
            Ok(_) => {}
        }
    }

    /// Applies a settings change at once and then stores it.
    fn change(&mut self, edit: impl FnOnce(&mut Settings)) {
        self.reload();
        edit(&mut self.settings);
        self.error = self.settings.save(&self.config).err();
        self.stamp = files::modified(&self.config);
        self.apply();
        self.refresh();
    }

    /// Handles what the user and Windows did to the widgets.
    fn widgets_changed(&mut self) {
        for event in self.widgets.handle() {
            match event {
                Event::Moved => {
                    let widgets = self.widgets.configs();
                    self.change(|s| s.widgets = widgets);
                }
                Event::Menu(id) => self.widgets.open_menu(id),
                Event::Click(Click::Panel) => self.action("show"),
                Event::Click(Click::Play) => shell::press(VK_MEDIA_PLAY_PAUSE),
                Event::Click(Click::Next) => shell::press(VK_MEDIA_NEXT_TRACK),
                Event::Click(Click::Previous) => shell::press(VK_MEDIA_PREV_TRACK),
                Event::Click(Click::Web(address)) => shell::open_web(&address),
                Event::Covered => self.update_widgets(),
            }
        }
    }

    /// An entry of the menu of a widget: `<window>:<option>:<value>`.
    fn widget_action(&mut self, action: &str) {
        let mut parts = action.split(':');
        let mut next = || parts.next().unwrap_or_default();
        let (id, option, value) = (next().parse(), next(), next().parse().unwrap_or(0));
        // It may have been closed while the menu was open.
        let Ok(id) = id else {
            return;
        };
        let Some(row) = self.widgets.index(id) else {
            return;
        };
        let Some(widget) = self.settings.widgets.get(row) else {
            return;
        };
        match option {
            "folder" => shell::open_folder(&widgets::resolve(&self.skins_dir(), &widget.skin)),
            "options" => self.open_quick(id),
            "edit" => self.action("edit-layout"),
            "reload" => {
                self.widgets.refresh(row);
                self.update_widgets();
                self.show_widgets();
            }
            _ => {
                let step = match option {
                    "opacity" => value - i32::from(widget.opacity),
                    "scale" => value - i32::from(widget.scale),
                    _ => value,
                };
                self.change(|s| gallery::edit(&mut s.widgets, row, option, step));
            }
        }
    }

    fn layout(&mut self, action: &str, name: &str) {
        self.change(|s| match action {
            "use" => s.use_layout(name),
            "save" => s.save_layout(name),
            "delete" => s.delete_layout(name),
            "close" => s.close_layout(),
            _ => {}
        });
    }

    fn apply(&mut self) {
        let _ = self
            .worker
            .send(Request::Settings(Box::new(self.settings.clone())));
        self.show_settings();
        self.sync_widgets();
    }

    fn sync_widgets(&mut self) {
        self.widgets.sync(&self.settings.widgets);
        self.update_widgets();
        self.show_widgets();
    }

    /// Updates the list of open widgets in the settings.
    fn show_widgets(&mut self) {
        let root = self.skins_dir();
        if let Some(Open {
            ui,
            widgets,
            all_skins,
            skins,
            comparison,
            ..
        }) = &mut self.panel
        {
            ui.set_editing(self.widgets.editing());
            widgets.update(self.widgets.views());
            for row in all_skins.iter_mut() {
                row.open = self
                    .settings
                    .widgets
                    .iter()
                    .filter(|w| {
                        row.folder == w.skin || row.folder == widgets::canonical(&root, &w.skin)
                    })
                    .count() as i32;
            }
            gallery::count_open(Some(&root), skins, &self.settings.widgets);
            comparison.set_vec(gallery::comparison(all_skins));
        }
        self.show_quick();
    }

    fn open_quick(&mut self, id: window::Id) {
        self.quick = None;
        let Some((near, work, scale)) = self.widgets.area(id) else {
            return;
        };
        let Some(view) = self
            .widgets
            .index(id)
            .and_then(|row| self.widgets.views().nth(row))
        else {
            return;
        };
        match Quick::open(id, near, work, scale, view) {
            Ok(quick) => {
                connect_quick(quick.ui());
                self.quick = Some(quick);
            }
            Err(e) => eprintln!("HW Monitor: {e}"),
        }
    }

    fn show_quick(&mut self) {
        let Some(quick) = &mut self.quick else {
            return;
        };
        let Some(row) = self.widgets.index(quick.window) else {
            self.quick = None;
            return;
        };
        if let Some((widget, skin, error)) = self.widgets.views().nth(row) {
            quick.update(widget, skin, error);
        } else {
            self.quick = None;
        }
    }

    fn quick_option(&mut self, option: &str, value: i32) {
        let Some(row) = self
            .quick
            .as_ref()
            .and_then(|q| self.widgets.index(q.window))
        else {
            return;
        };
        self.change(|s| gallery::edit(&mut s.widgets, row, option, value));
    }

    fn quick_variable(&mut self, name: &str, value: &str) {
        let Some(row) = self
            .quick
            .as_ref()
            .and_then(|q| self.widgets.index(q.window))
        else {
            return;
        };
        self.set_variable(row, name, value);
    }

    /// Reads the skins and draws their previews on another thread, if the Widgets
    /// section is open: with many skins it takes over a second. On the first
    /// visit the cards come in batches; after that the old ones stay until the
    /// new list is complete, so editing a skin does not empty the screen.
    fn show_skins(&mut self) {
        let root = self.skins_dir();
        let Some(Open {
            ui,
            all_skins,
            preview_theme,
            arriving,
            ..
        }) = &mut self.panel
        else {
            return;
        };
        if !(ui.get_settings_open() && ui.get_widgets_open()) {
            return;
        }
        self.previews += 1;
        let request = self.previews;
        let scale = ui.window().scale_factor();
        let theme = preview_theme.clone();
        let batch = if all_skins.is_empty() { 12 } else { usize::MAX };
        arriving.clear();
        ui.set_skins_loading(true);
        // Tests have no event loop to bring the batches back: they draw here.
        #[cfg(test)]
        gallery::cards(&root, scale, &theme, batch, |cards, done| {
            self.previews_arrived(request, cards, done);
        });
        #[cfg(not(test))]
        std::thread::spawn(move || {
            gallery::cards(&root, scale, &theme, batch, |cards, done| {
                let _ = slint::invoke_from_event_loop(move || {
                    on_ui(|app| app.previews_arrived(request, cards, done));
                });
            });
        });
    }

    /// A batch of `show_skins`.
    fn previews_arrived(&mut self, request: u64, cards: Vec<gallery::Card>, done: bool) {
        if request != self.previews {
            return;
        }
        let root = self.skins_dir();
        let Some(Open {
            ui,
            all_skins,
            skins,
            comparison,
            preview_theme,
            pack_filter,
            arriving,
            ..
        }) = &mut self.panel
        else {
            return;
        };
        // A refresh comes in a single batch, so only a first visit streams.
        arriving.extend(cards.into_iter().map(gallery::Card::view));
        if done {
            *all_skins = std::mem::take(arriving);
        } else {
            all_skins.clone_from(arriving);
        }
        for row in all_skins.iter_mut() {
            row.open = self
                .settings
                .widgets
                .iter()
                .filter(|w| {
                    row.folder == w.skin || row.folder == widgets::canonical(&root, &w.skin)
                })
                .count() as i32;
        }
        skins.set_vec(gallery::filter_pack(all_skins, pack_filter));
        comparison.set_vec(gallery::comparison(all_skins));
        ui.set_more_packs(ModelRc::new(VecModel::from(gallery::more_packs(all_skins))));
        ui.set_preview_theme(preview_theme.as_str().into());
        ui.set_pack_filter(pack_filter.as_str().into());
        ui.set_skins_loading(!done);
    }

    fn set_pack_filter(&mut self, filter: &str) {
        if let Some(Open {
            ui,
            all_skins,
            skins,
            pack_filter,
            ..
        }) = &mut self.panel
        {
            *pack_filter = filter.to_owned();
            ui.set_pack_filter(pack_filter.as_str().into());
            skins.set_vec(gallery::filter_pack(all_skins, pack_filter));
        }
    }

    fn set_preview_theme(&mut self, mode: &str) {
        if !matches!(mode, "dark" | "light") {
            return;
        }
        if let Some(Open { preview_theme, .. }) = &mut self.panel {
            if preview_theme == mode {
                return;
            }
            *preview_theme = mode.to_owned();
        }
        self.show_skins();
    }

    /// Opens one more widget with this skin.
    fn open_skin(&mut self, folder: &str) {
        let new = self.widgets.place_new(folder);
        self.change(|s| {
            if s.widgets.len() < MAX_WIDGETS {
                s.widgets.push(new);
            }
        });
    }

    fn set_variable(&mut self, row: usize, name: &str, value: &str) {
        let skin = self.widgets.views().nth(row).and_then(|(_, skin, _)| skin);
        let var = skin.and_then(|s| s.vars.iter().find(|v| v.name == name));
        if let Some(var) = var.cloned() {
            self.change(|s| {
                if let Some(widget) = s.widgets.get_mut(row) {
                    gallery::set_variable(&mut widget.vars, &var, value);
                }
            });
        }
    }

    fn skins_dir(&self) -> PathBuf {
        self.config.with_file_name("skins")
    }

    /// Fills the Widgets submenu. Done when the pointer reaches the icon, so
    /// that a skin that was just copied is there when the menu opens.
    fn list_skins(&mut self) {
        let root = self.skins_dir();
        let skins = widgets::catalog(&root);
        let open = &self.settings.widgets;
        let items = skins.into_iter().map(|entry| SkinItem {
            open: open.iter().any(|w| {
                w.skin == entry.folder || widgets::canonical(&root, &w.skin) == entry.folder
            }),
            folder: entry.folder,
            pack: if entry.pack.is_empty() {
                String::new()
            } else {
                entry.pack_name
            },
            name: entry.name,
        });
        let menu = WidgetMenu {
            skins: items.collect(),
            layouts: self.settings.layouts.keys().cloned().collect(),
            layout: self.settings.layout.clone(),
            any: !open.is_empty(),
            editing: self.widgets.editing(),
        };
        if let Some(tray) = &mut self.tray {
            tray.set_widgets(menu);
        }
    }

    /// Opens a widget with this skin, or closes all the ones it has.
    fn toggle_skin(&mut self, folder: &str) {
        let root = self.skins_dir();
        let target = widgets::canonical(&root, folder);
        if self
            .settings
            .widgets
            .iter()
            .any(|w| w.skin == target || widgets::canonical(&root, &w.skin) == target)
        {
            self.change(|s| {
                s.widgets
                    .retain(|w| w.skin != target && widgets::canonical(&root, &w.skin) != target)
            });
        } else {
            self.open_skin(&target);
        }
    }

    /// Windows ticks the entries by itself, even if the action did not work.
    fn restore_menu(&mut self) {
        if let Some(tray) = &mut self.tray {
            tray.forget_widgets();
        }
        self.list_skins();
    }

    fn update_widgets(&mut self) {
        let wanted = self.widgets.wanted();
        if wanted != self.demand {
            self.demand = wanted.clone();
            let _ = self.worker.send(Request::Widgets(wanted));
        }
        self.sources
            .want(self.widgets.sources(), &self.settings.city);
        let panel = self
            .panel
            .as_ref()
            .is_some_and(|p| !p.ui.window().is_minimized());
        let asleep =
            self.widgets.sleeping() && self.hover.is_none() && self.quick.is_none() && !panel;
        if asleep != self.asleep {
            self.asleep = asleep;
            let _ = self.worker.send(Request::Sleep(asleep));
        }
        let live = self.sources.read();
        self.widgets
            .update(&self.state.lock(), &self.settings, &live);
        animate(&self.widgets, &self.frame);
        if self.widgets.is_empty() {
            self.second.stop();
        } else {
            // A little late on purpose: early would repeat the same second.
            let rest = 1010 - u64::from(Clock::now().millisecond);
            self.second
                .start(TimerMode::SingleShot, Duration::from_millis(rest), || {
                    on_ui(|app| {
                        if app.widgets.reload() {
                            app.show_widgets();
                            app.show_skins();
                        }
                        app.update_widgets();
                    })
                });
        }
    }

    fn show_settings(&self) {
        if let Some(Open { ui, .. }) = &self.panel {
            ui.set_prefs(preferences(&self.settings));
            let (note, button) = self.update.text(update::installed());
            ui.set_about(About {
                version: update::VERSION.into(),
                note: note.into(),
                button: button.into(),
            });
            ui.set_groups(groups(&self.settings));
            let names = self.settings.layouts.keys().map(Into::into);
            ui.set_profiles(ModelRc::new(names.collect::<VecModel<_>>()));
            ui.set_profile(self.settings.layout.as_str().into());
            ui.set_city(self.settings.city.as_str().into());
        }
    }

    fn flag(&mut self, name: &str, on: bool) {
        if name == "startup"
            && let Err(e) = startup::set(on)
        {
            self.error = Some(startup_error(e));
            self.refresh();
            return;
        }
        self.change(|s| match name {
            "startup" => s.start_with_windows = on,
            "minimized" => s.start_minimized = on,
            "dynamic-icon" => s.dynamic_icon = on,
            "fahrenheit" => s.fahrenheit = on,
            "updates" => s.check_updates = on,
            _ => {}
        });
    }

    fn show(&mut self) -> Result<(), slint::PlatformError> {
        if self.panel.is_none() {
            let ui = Panel::new()?;
            connect(&ui);
            let sections = Sections::default();
            ui.set_sections(sections.model.clone().into());
            let widgets = gallery::Rows::default();
            ui.set_widgets(widgets.model.clone().into());
            let skins = Rc::<VecModel<SkinView>>::default();
            ui.set_skins(skins.clone().into());
            let comparison = Rc::<VecModel<CompareRow>>::default();
            ui.set_comparison(comparison.clone().into());
            let handle = ui.clone_strong();
            self.panel = Some(Open {
                ui,
                sections,
                widgets,
                all_skins: Vec::new(),
                skins,
                comparison,
                preview_theme: "dark".into(),
                pack_filter: "all".into(),
                arriving: Vec::new(),
            });
            self.show_settings();
            self.show_widgets();
            self.refresh();
            // The native window is created later, so it is placed beforehand.
            if let Some((work, scale)) = popup::pointer_monitor() {
                let (w, h) = (work.right - work.left, work.bottom - work.top);
                let width = (880. * scale).min(w as f32 * 0.94) as i32;
                let height = (704. * scale).min(h as f32 * 0.94) as i32;
                handle
                    .window()
                    .set_size(PhysicalSize::new(width as u32, height as u32));
                handle.window().set_position(PhysicalPosition::new(
                    work.left + (w - width) / 2,
                    work.top + (h - height) / 2,
                ));
            }
            handle.show()?;
        }
        if let Some(Open { ui, .. }) = &self.panel {
            ui.window().set_minimized(false);
            ui.window().with_winit_window(|win| win.focus_window());
        }
        self.refresh();
        Ok(())
    }

    /// Dropping the window frees its buffers. Sampling continues.
    fn close_panel(&mut self) {
        if let Some(Open { ui, .. }) = self.panel.take() {
            let _ = ui.hide();
        }
    }

    fn close_hover(&mut self) {
        self.hover_timer.stop();
        self.hover = None;
    }

    /// Waits a moment before opening so that crossing the taskbar does not
    /// flash the popup, then keeps checking that the pointer is still there.
    fn watch_hover(&mut self) {
        if self.dismissed || self.hover_timer.running() {
            return;
        }
        self.hover_timer
            .start(TimerMode::Repeated, Duration::from_millis(120), || {
                on_ui(|app| {
                    let rect = app.tray.as_ref().and_then(Tray::rect);
                    match rect.filter(popup::pointer_over) {
                        None => app.close_hover(),
                        Some(rect) if app.hover.is_none() => {
                            let state = app.state.lock();
                            app.hover = Hover::open(rect, &state, &app.settings, app.paused)
                                .inspect_err(|e| eprintln!("HW Monitor: {e}"))
                                .ok();
                        }
                        Some(_) => {}
                    }
                })
            });
    }

    fn action(&mut self, action: &str) {
        match action {
            "show" | "settings" | "widgets" => {
                if let Err(e) = self.show() {
                    eprintln!("HW Monitor: {e}");
                } else if action != "show"
                    && let Some(Open { ui, .. }) = &self.panel
                {
                    ui.set_settings_open(true);
                    if action == "widgets" {
                        ui.set_widgets_open(true);
                        self.show_skins();
                    }
                }
            }
            "widgets-closed" => {
                // A request still on its way is not wanted any more.
                self.previews += 1;
                if let Some(Open {
                    all_skins,
                    skins,
                    comparison,
                    ..
                }) = &mut self.panel
                {
                    all_skins.clear();
                    skins.clear();
                    comparison.clear();
                }
            }
            "close" => self.close_panel(),
            "quick-close" => self.quick = None,
            "quick-more" => {
                self.quick = None;
                self.action("widgets");
            }
            "update" => {
                self.update = update::advance(&self.update);
                self.show_settings();
            }
            "pause" => {
                self.paused = !self.paused;
                let _ = self.worker.send(Request::Pause(self.paused));
                self.refresh();
            }
            "enter" => {
                self.dismissed = false;
                self.list_skins();
                self.watch_hover();
            }
            "hover" => self.watch_hover(),
            "leave" => self.dismissed = false,
            "dismiss" => {
                self.dismissed = true;
                self.close_hover();
            }
            "quit" => {
                self.quick = None;
                self.close_hover();
                self.close_panel();
                self.widgets.sync(&[]);
                self.second.stop();
                let _ = slint::quit_event_loop();
            }
            "edit-layout" => {
                self.widgets.set_editing(!self.widgets.editing());
                self.update_widgets();
                self.show_widgets();
                self.restore_menu();
            }
            "close-widgets" => {
                self.layout("close", "");
                self.restore_menu();
            }
            _ if action.starts_with("widget:") => {
                self.toggle_skin(&action[7..]);
                self.restore_menu();
            }
            _ if action.starts_with("layout:") => {
                self.layout("use", &action[7..]);
                self.restore_menu();
            }
            _ if action.starts_with("at:") => self.widget_action(&action[3..]),
            _ => {
                if let Some(Open { ui, .. }) = &self.panel {
                    let window = ui.window();
                    match action {
                        "minimize" => window.set_minimized(true),
                        "maximize" => window.set_maximized(!window.is_maximized()),
                        _ => {}
                    }
                }
            }
        }
    }
}

/// Draws the widgets again in a moment if something in them is moving.
fn animate(widgets: &Widgets, frame: &Timer) {
    if widgets.moving() {
        frame.start(TimerMode::SingleShot, Duration::from_millis(33), || {
            on_ui(|app| {
                let live = app.sources.read();
                let state = app.state.lock();
                app.widgets.advance(&state, &app.settings, &live, None);
                drop(state);
                animate(&app.widgets, &app.frame);
            })
        });
    }
}

fn startup_error(e: std::io::Error) -> String {
    format!("No se pudo cambiar el inicio con Windows: {e}")
}

fn preferences(s: &Settings) -> Preferences {
    let t = &s.thresholds;
    let limits: Vec<i32> = [t.load, t.temperature, t.memory]
        .iter()
        .flatten()
        .map(|v| *v as i32)
        .collect();
    Preferences {
        interval: s.interval_ms as i32,
        fahrenheit: s.fahrenheit,
        startup: s.start_with_windows,
        updates: s.check_updates,
        minimized: s.start_minimized,
        dynamic_icon: s.dynamic_icon,
        limits: ModelRc::new(VecModel::from(limits)),
    }
}

fn groups(s: &Settings) -> ModelRc<ToggleGroup> {
    let group = |section: Section| {
        let items: Vec<_> = Metric::ALL
            .iter()
            .filter(|m| m.section() == section)
            .map(|&m| Toggle {
                id: m as i32,
                label: m.label().into(),
                panel: s.metrics[m].panel,
                tray: s.metrics[m].tray,
            })
            .collect();
        ToggleGroup {
            title: section.title().into(),
            items: ModelRc::new(VecModel::from(items)),
        }
    };
    ModelRc::new(VecModel::from(Section::ALL.map(group).to_vec()))
}

fn connect(ui: &Panel) {
    ui.window().on_close_requested(|| {
        post("close");
        slint::CloseRequestResponse::KeepWindowShown
    });
    let weak = ui.as_weak();
    ui.on_action(move |action| {
        // Dragging has to start while the button is still down.
        if action == "drag" {
            if let Some(ui) = weak.upgrade() {
                ui.window().with_winit_window(|w| {
                    let _ = w.drag_window();
                });
            }
        } else {
            post(&action);
        }
    });
    let weak = ui.as_weak();
    ui.on_resize(move |direction| {
        let direction = match direction.as_str() {
            "w" => ResizeDirection::West,
            "e" => ResizeDirection::East,
            "n" => ResizeDirection::North,
            "s" => ResizeDirection::South,
            "nw" => ResizeDirection::NorthWest,
            "ne" => ResizeDirection::NorthEast,
            "sw" => ResizeDirection::SouthWest,
            _ => ResizeDirection::SouthEast,
        };
        if let Some(ui) = weak.upgrade() {
            ui.window().with_winit_window(|w| {
                let _ = w.drag_resize_window(direction);
            });
        }
    });
    ui.on_toggle(|id, tray, on| {
        if let Some(&m) = Metric::ALL.get(id as usize) {
            on_ui(|app| {
                app.change(|s| {
                    let place = &mut s.metrics[m];
                    *(if tray {
                        &mut place.tray
                    } else {
                        &mut place.panel
                    }) = on;
                })
            });
        }
    });
    ui.on_interval(|ms| {
        if INTERVALS.contains(&(ms as u64)) {
            on_ui(|app| app.change(|s| s.interval_ms = ms as u64));
        }
    });
    ui.on_flag(|name, on| on_ui(|app| app.flag(&name, on)));
    ui.on_skin(|action, folder| {
        on_ui(|app| match action.as_str() {
            "open" => app.open_skin(&folder),
            "folder" => shell::open_folder(&widgets::resolve(&app.skins_dir(), folder.as_str())),
            _ => {}
        });
    });
    ui.on_preview_theme_changed(|mode| on_ui(|app| app.set_preview_theme(&mode)));
    ui.on_pack_filter_changed(|filter| on_ui(|app| app.set_pack_filter(&filter)));
    ui.on_widget(|row, option, value| {
        on_ui(|app| app.change(|s| gallery::edit(&mut s.widgets, row as usize, &option, value)));
    });
    ui.on_weather(|city| {
        let city = settings::city(&city);
        on_ui(|app| app.change(|s| s.city = city));
    });
    ui.on_layout(|action, name| on_ui(|app| app.layout(&action, &name)));
    ui.on_variable(|row, name, value| {
        on_ui(|app| app.set_variable(row as usize, &name, &value));
    });
    ui.on_limit(|index, delta| {
        on_ui(|app| app.change(|s| s.thresholds.step(index as usize, delta as f64)))
    });
}

fn connect_quick(ui: &QuickOptions) {
    let weak = ui.as_weak();
    ui.on_action(move |action| match action.as_str() {
        // Dragging has to start while the button is still down.
        "drag" => {
            if let Some(ui) = weak.upgrade() {
                ui.window().with_winit_window(|w| {
                    let _ = w.drag_window();
                });
            }
        }
        "close" => post("quick-close"),
        "more" => post("quick-more"),
        _ => {}
    });
    ui.on_option(|name, value| on_ui(|app| app.quick_option(&name, value)));
    ui.on_variable(|name, value| on_ui(|app| app.quick_variable(&name, &value)));
}

#[derive(Clone, Copy, PartialEq)]
pub enum Launch {
    /// Opened by the user.
    Panel,
    /// Opened by Windows: the settings decide.
    Startup,
    Tray,
}

pub fn run(config: PathBuf, launch: Launch) -> Result<(), Box<dyn std::error::Error>> {
    let (settings, error) = match Settings::load(&config) {
        Ok(s) => (s, None),
        Err(e) => (Settings::default(), Some(e)),
    };
    let hidden = launch == Launch::Tray || launch == Launch::Startup && settings.start_minimized;
    let Some(instance) = Instance::acquire(hidden)? else {
        return Ok(());
    };
    if settings.start_with_windows
        && let Err(e) = startup::set(true)
    {
        eprintln!("HW Monitor: {e}");
    }
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(popup::window_attributes)
        .select()?;
    update::clean();
    let state = Shared::new();
    let worker = worker::start(&settings, state.clone());
    let mut app = App::new(config, settings, worker, state);
    app.error = error;
    app.tray = Some(Tray::install()?);
    APP.set(Some(app));
    let _ = slint::invoke_from_event_loop(|| {
        on_ui(|app| {
            app.sync_widgets();
            app.list_skins();
            app.refresh();
        })
    });
    instance.listen();
    if !hidden {
        post("show");
    }
    slint::run_event_loop_until_quit()?;
    APP.set(None);
    Ok(())
}

#[cfg(test)]
#[path = "desktop_tests.rs"]
mod tests;
