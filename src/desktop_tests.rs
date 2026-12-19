use super::*;
use slint::Model;
use std::sync::mpsc::{self, Receiver};

fn init() -> (tempfile::TempDir, Panel, Receiver<Request>) {
    i_slint_backend_testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.json");
    let (tx, rx) = mpsc::channel();
    let mut app = App::new(config, Settings::default(), tx, Shared::new());
    app.show().unwrap();
    let ui = app.panel.as_ref().unwrap().ui.clone_strong();
    APP.set(Some(app));
    (dir, ui, rx)
}

#[test]
fn changes_apply_and_persist_without_restarting() {
    let (dir, ui, rx) = init();
    ui.invoke_toggle(Metric::Ram as i32, false, false);
    ui.invoke_interval(500);
    ui.invoke_interval(123);
    ui.invoke_flag("fahrenheit".into(), true);
    ui.invoke_limit(0, -5);
    let saved = Settings::load(&dir.path().join("config.json")).unwrap();
    assert!(!saved.metrics[Metric::Ram].panel);
    assert!(saved.metrics[Metric::Ram].tray);
    assert_eq!(saved.interval_ms, 500);
    assert!(saved.fahrenheit);
    assert_eq!(saved.thresholds.load, [65., 90.]);
    let sent: Vec<_> = rx.try_iter().collect();
    assert_eq!(sent.len(), 4);
    assert!(matches!(sent.last(), Some(Request::Settings(s)) if **s == saved));
    assert_eq!(ui.get_prefs().interval, 500);
    APP.set(None);
}

#[test]
fn closing_the_panel_keeps_the_app_and_pause_reaches_the_worker() {
    let (_dir, _ui, rx) = init();
    on_ui(|app| {
        app.action("pause");
        assert!(app.paused);
        app.action("close");
        assert!(app.panel.is_none());
        app.action("show");
        assert!(app.panel.is_some());
    });
    assert!(matches!(rx.try_recv(), Ok(Request::Pause(true))));
    APP.set(None);
}

#[test]
fn skins_open_and_close_from_the_menu() {
    let (dir, ui, rx) = init();
    let skin = dir.path().join("skins/mio");
    std::fs::create_dir_all(&skin).unwrap();
    std::fs::write(
        skin.join("skin.toml"),
        "[skin]\nformat = 1\nname = \"Mío\"\nsize = [50, 20]\n\
         [vars]\nfrase = \"Hola\"\n\
         [[meter]]\ntype = \"text\"\ntext = \"{net.down}\"\n",
    )
    .unwrap();
    let saved = || {
        Settings::load(&dir.path().join("config.json"))
            .unwrap()
            .widgets
    };
    on_ui(|app| {
        assert_eq!(
            widgets::installed(&app.skins_dir()),
            [("mio".into(), "Mío".into())]
        );
        app.action("widget:mio");
    });
    assert_eq!(saved().len(), 1);
    // The metric is read although it is off in the panel and the tray.
    let asked = |on: bool| {
        rx.try_iter()
            .any(|r| matches!(r, Request::Widgets(t) if t[Metric::NetDown] == on))
    };
    assert!(asked(true));
    // What the settings screen shows and does.
    assert_eq!(ui.get_widgets().row_data(0).unwrap().title, "Mío");
    ui.invoke_skin("open".into(), "mio".into());
    ui.invoke_widget(1, "opacity".into(), -30);
    ui.invoke_variable(1, "frase".into(), "Chau".into());
    let second = saved().remove(1);
    assert_eq!(
        (second.opacity, second.vars["frase"].as_str()),
        (70, "Chau")
    );
    assert_eq!(ui.get_widgets().row_count(), 2);
    on_ui(|app| app.action("widget:mio"));
    assert!(saved().is_empty());
    assert!(asked(false));
    APP.set(None);
}

/// A skin with a text and a colour to change.
fn add_skin(dir: &tempfile::TempDir, folder: &str) {
    let skin = dir.path().join("skins").join(folder);
    std::fs::create_dir_all(&skin).unwrap();
    std::fs::write(
        skin.join("skin.toml"),
        "[skin]\nformat = 1\nname = \"Mío\"\nsize = [50, 20]\n\
         [vars]\nfrase = \"Hola\"\ntono = \"#ffffff\"\n\
         [[meter]]\ntype = \"text\"\ntext = \"{net.down}\"\n",
    )
    .unwrap();
}

#[test]
fn layouts_and_menu_entries_change_the_widgets() {
    let (dir, ui, _rx) = init();
    add_skin(&dir, "mio");
    on_ui(|app| app.action("edit-layout"));
    assert!(!ui.get_editing(), "there is nothing to edit");
    ui.invoke_skin("open".into(), "mio".into());
    ui.invoke_layout("save".into(), "Trabajo".into());
    ui.invoke_layout("save".into(), "Juego".into());
    assert_eq!(ui.get_profiles().row_count(), 2);
    assert_eq!(ui.get_profile(), "Juego");
    on_ui(|app| {
        app.action("edit-layout");
        let id = app.widgets.id(0);
        app.action(&format!("at:{id}:opacity:40"));
        app.action(&format!("at:{id}:locked:1"));
        let widget = &app.settings.widgets[0];
        assert_eq!((widget.opacity, widget.locked), (40, true));
        app.action(&format!("at:{id}:close:0"));
        app.action(&format!("at:{id}:close:0"));
        assert!(app.settings.widgets.is_empty());
    });
    assert!(!ui.get_editing(), "closing the last one ends the edition");
    on_ui(|app| {
        app.action("layout:Trabajo");
        assert_eq!(app.settings.widgets[0].opacity, 100);
        app.action("layout:Juego");
        assert!(app.settings.widgets.is_empty());
    });
    APP.set(None);
}

#[test]
fn skins_are_only_loaded_while_their_section_is_open() {
    let (dir, ui, _rx) = init();
    add_skin(&dir, "mio");
    let opens = || ui.get_skins().iter().map(|s| s.open).collect::<Vec<_>>();
    assert!(opens().is_empty());
    on_ui(|app| app.action("widgets"));
    assert!(ui.get_settings_open() && ui.get_widgets_open());
    assert_eq!(opens(), [0]);
    ui.invoke_skin("open".into(), "mio".into());
    ui.invoke_skin("open".into(), "mio".into());
    assert_eq!(opens(), [2]);
    ui.invoke_widget(0, "close".into(), 0);
    assert_eq!(opens(), [1]);
    on_ui(|app| app.action("widgets-closed"));
    assert!(opens().is_empty());
    // From the tray, with the panel closed.
    on_ui(|app| {
        app.action("close");
        app.action("widgets");
        assert_eq!(app.panel.as_ref().unwrap().skins.row_count(), 1);
    });
    APP.set(None);
}

#[test]
fn fields_store_their_text_before_the_next_click_acts() {
    use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    let (dir, ui, _rx) = init();
    add_skin(&dir, "mio");
    ui.window().set_size(PhysicalSize::new(900, 1600));
    on_ui(|app| app.action("widgets"));
    ui.invoke_skin("open".into(), "mio".into());
    ui.invoke_skin("open".into(), "mio".into());
    let find = |label: &str| {
        mock_elapsed_time(Duration::from_millis(10));
        let mut found = ElementHandle::find_by_accessible_label(&ui, label);
        found.next().unwrap_or_else(|| panic!("{label}"))
    };
    let click = |label: &str| {
        find(label).mock_single_click(PointerEventButton::Left);
        mock_elapsed_time(Duration::from_millis(10));
    };
    let key = |text: slint::SharedString| {
        let window = ui.window();
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
        mock_elapsed_time(Duration::from_millis(10));
    };
    let shown = |label: &str| find(label).accessible_value().unwrap();
    let saved = |row: usize, name: &str| {
        let settings = Settings::load(&dir.path().join("config.json")).unwrap();
        settings.widgets[row].vars.get(name).cloned()
    };
    click("Mío 2: mostrar opciones");
    let (text, color) = ("Mío 2: frase", "Mío 2: tono");
    click(text);
    key("X".into());
    assert_eq!(saved(1, "frase"), None);
    key(Key::Return.into());
    let first = saved(1, "frase").unwrap();
    assert!(first.contains('X'), "{first}");

    // An invalid colour goes back, and a preset wins over half-written text.
    click(color);
    key("z".into());
    key(Key::Return.into());
    assert_eq!(shown(color), "#ffffff");
    key("z".into());
    click("Mío 2: tono: verde");
    assert_eq!(shown(color), "#3ecf8e");
    assert_eq!(saved(1, "tono").unwrap(), "#3ecf8e");

    // Closing the widget above moves this one up, with its text.
    click(text);
    key("Y".into());
    click("Mío 1: cerrar");
    let second = saved(0, "frase").unwrap();
    assert!(second.contains('Y'), "{second}");
    assert_eq!(shown("Mío 1: frase"), second.as_str());

    // Neither does it come back after a reset.
    click("Mío 1: frase");
    key("Z".into());
    click("Mío 1: restablecer los valores del skin");
    assert_eq!((saved(0, "frase"), saved(0, "tono")), (None, None));

    // Escape first leaves the field and then the settings.
    click("Mío 1: frase");
    key("W".into());
    key(Key::Escape.into());
    assert_eq!(shown("Mío 1: frase"), "Hola");
    assert!(ui.get_settings_open());
    key(Key::Escape.into());
    assert!(!ui.get_settings_open() && !ui.get_widgets_open());
    assert_eq!(saved(0, "frase"), None);
    APP.set(None);
}

#[test]
fn closing_a_widget_keeps_the_view_where_it_was() {
    use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
    use slint::{
        LogicalPosition,
        platform::{PointerEventButton, WindowEvent},
    };
    let (dir, ui, _rx) = init();
    add_skin(&dir, "mio");
    // A long list of skins, as after adapting whole packs: the middle of the
    // section falls far above the open widgets.
    for i in 0..40 {
        add_skin(&dir, &format!("otra{i}"));
    }
    ui.window().set_size(PhysicalSize::new(900, 700));
    on_ui(|app| app.action("widgets"));
    for _ in 0..6 {
        ui.invoke_skin("open".into(), "mio".into());
    }
    let find = |label: &str| {
        // Long enough for a smooth scroll to end.
        mock_elapsed_time(Duration::from_millis(1000));
        let mut found = ElementHandle::find_by_accessible_label(&ui, label);
        found.next().unwrap_or_else(|| panic!("{label}"))
    };
    // Down to the open widgets, at the end.
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(450., 400.),
        delta_x: 0.,
        delta_y: -50000.,
    });
    let scrolled = find("Mío 1: cerrar").absolute_position().y;
    find("Mío 6: cerrar").mock_single_click(PointerEventButton::Left);
    // The close waits for a timer, and then the view would glide.
    mock_elapsed_time(Duration::from_millis(1000));
    // One row less can pull the view up by that row, and no more. Out of sight,
    // the row is not found at all.
    mock_elapsed_time(Duration::from_millis(1000));
    let after = ElementHandle::find_by_accessible_label(&ui, "Mío 1: cerrar")
        .next()
        .map(|row| row.absolute_position().y);
    assert!(
        after.is_some_and(|y| y < scrolled + 150.),
        "{scrolled} {after:?}"
    );
    on_ui(|app| assert_eq!(app.settings.widgets.len(), 5));
    APP.set(None);
}

#[test]
fn missing_intel_gpu_is_announced() {
    let (_dir, ui, _rx) = init();
    assert!(ui.get_warning().is_empty());
    on_ui(|app| {
        app.state.lock().readings[Metric::IgpuLoad] = Reading::missing(INTEL_ABSENT);
        app.refresh();
    });
    // There is nothing to look for in an ARM computer.
    let intel = cfg!(target_arch = "x86_64");
    assert_eq!(ui.get_warning().contains("BIOS"), intel);
    APP.set(None);
}

#[test]
fn popup_knows_its_full_height_before_it_is_shown() {
    i_slint_backend_testing::init_no_event_loop();
    let icon = tray_icon::Rect::default();
    let (state, settings) = (crate::state::State::new(), Settings::default());
    let mut hover = Hover::open(icon, &state, &settings, false).unwrap();
    let first = hover.height();
    hover.update(&state, &settings, false);
    assert!(first > 200., "{first}");
    assert_eq!(first, hover.height());
}

#[test]
fn edits_made_to_the_file_by_hand_are_applied() {
    let (dir, ui, rx) = init();
    let path = dir.path().join("config.json");
    // Explicit times: two quick writes may share one timestamp.
    let write = |text: &str, seconds: u64| {
        std::fs::write(&path, text).unwrap();
        let time = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000_000 + seconds);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(time).unwrap();
        on_ui(App::sampled);
    };
    write(r#"{"interval_ms":5000,"temperature_unit":"F"}"#, 1);
    assert!(matches!(rx.try_recv(), Ok(Request::Settings(s)) if s.interval_ms == 5000));
    assert!(ui.get_prefs().fahrenheit);
    on_ui(App::sampled);
    assert!(rx.try_recv().is_err());

    write("{ half written", 2);
    assert!(ui.get_warning().contains("config.json"));
    assert_eq!(ui.get_prefs().interval, 5000);

    write(r#"{"interval_ms":500}"#, 3);
    assert!(ui.get_warning().is_empty());
    assert_eq!(ui.get_prefs().interval, 500);

    std::fs::remove_file(&path).unwrap();
    on_ui(App::sampled);
    assert_eq!(ui.get_prefs().interval, 500);
    APP.set(None);
}

#[test]
fn new_versions_are_announced_but_only_looked_for_when_asked() {
    let (dir, ui, _rx) = init();
    on_ui(App::sampled);
    assert_eq!(ui.get_about().version, update::VERSION);
    assert_eq!(ui.get_about().button, "Buscar");
    assert!(ui.get_warning().is_empty());
    on_ui(|app| assert!(app.looked.is_none()));
    ui.invoke_flag("updates".into(), true);
    let saved = Settings::load(&dir.path().join("config.json")).unwrap();
    assert!(saved.check_updates);
    APP.set(None);
}

#[test]
fn quick_options_follow_their_widget_and_close_with_it() {
    let (dir, ui, _rx) = init();
    add_skin(&dir, "mio");
    ui.invoke_skin("open".into(), "mio".into());
    ui.invoke_skin("open".into(), "mio".into());
    let mut quick_ui = None;
    let mut quick_window = 0;
    let mut scale = 0.;
    on_ui(|app| {
        let id = app.widgets.id(1);
        app.widget_action(&format!("{id}:options:0"));
        let quick = app.quick.as_ref().unwrap();
        quick_window = quick.window;
        quick_ui = Some(quick.ui().clone_strong());
        scale = app.widgets.area(id).unwrap().2;
    });
    let quick_ui = quick_ui.unwrap();
    // As tall as everything in it, the rows of both variables included.
    let content = quick_ui.get_content_height();
    assert!(content > 400., "{content}");
    let height = quick_ui.window().size().height;
    assert_eq!(height, (content * scale).ceil() as u32);
    quick_ui.invoke_option("opacity".into(), -20);
    let saved = Settings::load(&dir.path().join("config.json")).unwrap();
    assert_eq!(saved.widgets[1].opacity, 80);
    quick_ui.invoke_variable("tono".into(), "#3ecf8e".into());
    let saved = Settings::load(&dir.path().join("config.json")).unwrap();
    assert_eq!(saved.widgets[1].vars["tono"], "#3ecf8e");
    assert_eq!(quick_ui.get_item().opacity, 80);

    ui.invoke_widget(0, "close".into(), 0);
    on_ui(|app| {
        assert!(app.quick.is_some());
        assert_eq!(app.widgets.index(quick_window), Some(0));
    });
    assert_eq!(quick_ui.get_item().opacity, 80);

    ui.invoke_widget(0, "close".into(), 0);
    on_ui(|app| assert!(app.quick.is_none()));

    ui.invoke_skin("open".into(), "mio".into());
    on_ui(|app| {
        let id = app.widgets.id(0);
        app.widget_action(&format!("{id}:options:0"));
        assert!(app.quick.is_some());
        app.action("quick-close");
        assert!(app.quick.is_none());
    });
    APP.set(None);
}
