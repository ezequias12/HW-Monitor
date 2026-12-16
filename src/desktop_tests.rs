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

#[test]
fn missing_intel_gpu_is_announced() {
    let (_dir, ui, _rx) = init();
    assert!(ui.get_warning().is_empty());
    on_ui(|app| {
        app.state.lock().readings[Metric::IgpuLoad] = Reading::missing(INTEL_ABSENT);
        app.refresh();
    });
    assert!(ui.get_warning().contains("BIOS"));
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
