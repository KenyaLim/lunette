//! Run separately on a graphical desktop with cargo test --release -- --ignored --nocapture.
use super::*;
use std::time::Instant;

fn wait(ms: u64) {
    let loop_ = glib::MainLoop::new(None, false);
    let done = loop_.clone();
    glib::timeout_add_local_once(Duration::from_millis(ms), move || done.quit());
    loop_.run();
}
fn cpu_ticks(children: bool) -> u64 {
    let raw = fs::read_to_string("/proc/self/stat").unwrap();
    raw.rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .skip(if children { 13 } else { 11 })
        .take(2)
        .map(|n| n.parse::<u64>().unwrap())
        .sum()
}
fn measure(app: &App, mode: &str) {
    let freq = std::process::Command::new("getconf")
        .arg("CLK_TCK")
        .output()
        .unwrap();
    let ticks = String::from_utf8(freq.stdout)
        .unwrap()
        .trim()
        .parse::<f64>()
        .unwrap();
    let now = Instant::now();
    let before = cpu_ticks(false);
    let children = cpu_ticks(true);
    wait(if std::env::var_os("LUNETTE_QUICK_TEST").is_some() {
        1200
    } else {
        15000
    });
    let cpu = (cpu_ticks(false) - before) as f64 / ticks;
    let child_cpu = (cpu_ticks(true) - children) as f64 / ticks;
    let elapsed = now.elapsed().as_secs_f64();
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let peak = status.lines().find(|s| s.starts_with("VmHWM:")).unwrap();
    println!(
        "{mode}: {:?} at {:?}, {elapsed:.3}s elapsed, {cpu:.3}s CPU, {child_cpu:.3}s reaped child CPU, {peak}",
        app.window.size(),
        app.window.position()
    );
}
fn check_right_peek(panel: &gtk::Widget, bunny: &gtk::Widget) {
    assert!(bunny.is_mapped());
    assert_eq!(
        bunny.translate_coordinates(panel, 0, 0),
        Some((panel.allocated_width(), 0))
    );
}

fn check_arrow(panel: &gtk::Widget) {
    let icon = find(panel, "chevron").unwrap();
    assert!(icon.is_mapped());
    let (x, _) = icon.translate_coordinates(panel, 0, 0).unwrap();
    assert_eq!(panel.allocated_width() - x - icon.allocated_width(), 10);
}
fn click(app: &App) {
    let toggle = find(app.window.upcast_ref(), "toggle")
        .unwrap()
        .downcast::<gtk::Button>()
        .unwrap();
    toggle.emit_clicked();
    wait(1500);
}
#[test]
#[ignore = "requires an X11 desktop"]
fn desktop_smoke() {
    let app = start(Config::parse(r#"{"desktop_alerts":false}"#), None);
    // Ignore real pointer input while the test drives its own header.
    app.window.window().unwrap().set_pass_through(true);
    wait(1500);
    let initial = (app.window.size(), app.window.position());
    let (x, y) = initial.1;
    app.drop_at(x, y, x - 50, y + 32);
    wait(400);
    assert_eq!(app.window.position(), (x - 50, y + 32));
    let pos = app.dir.join("config.json");
    let saved = Config::load(&fs::read_to_string(&pos).unwrap());
    assert_eq!(saved.n("offset_x"), -50);
    find(app.window.upcast_ref(), "reset-position")
        .unwrap()
        .downcast::<gtk::Button>()
        .unwrap()
        .emit_clicked();
    wait(400);
    assert_eq!(app.window.position(), initial.1);
    assert_eq!(
        Config::load(&fs::read_to_string(&pos).unwrap()).n("monitor"),
        -1
    );
    if std::env::var_os("LUNETTE_ISOLATED_BUS").is_some() {
        panel_bridge(&app);
    }
    fs::remove_file(pos).unwrap();
    measure(&app, "compact");
    let header_time = find(app.window.upcast_ref(), "header-time").unwrap();
    assert!(!header_time.is_mapped());
    let bunny = find(app.window.upcast_ref(), "mascot").unwrap();
    let panel = find(app.window.upcast_ref(), "lunette").unwrap();
    check_right_peek(&panel, &bunny);
    assert_eq!(initial.0 .1, 30);
    assert_eq!(panel.allocated_height(), 30);
    assert!(!app.expanded.get());
    assert!(find(app.window.upcast_ref(), "drag-handle")
        .unwrap()
        .is_mapped());
    check_arrow(&panel);
    snapshot(&app, "compact");
    app.hover.cross(true);
    app.hover.cross(false);
    wait(300);
    assert!(!app.expanded.get());
    app.hover.cross(true);
    wait(700);
    assert!(app.expanded.get() && bunny.is_mapped());
    snapshot(&app, "hover");
    check_right_peek(&panel, &bunny);
    app.hover.cross(false);
    wait(100);
    app.hover.cross(true);
    wait(300);
    assert!(app.expanded.get());
    find(app.window.upcast_ref(), "mascot")
        .unwrap()
        .downcast::<gtk::Button>()
        .unwrap()
        .emit_clicked();
    wait(230);
    assert!(app.expanded.get());
    snapshot(&app, "jump");
    assert!(app.window.size().1 > (initial.0).1);
    assert!(header_time.is_mapped());
    measure(&app, "expanded");
    if std::env::var_os("LUNETTE_TEST_IMAGES").is_some() {
        wait(1450);
        for i in 0..40 {
            snapshot(&app, &format!("music-{i:02}"));
            wait(66);
        }
    }
    snapshot(&app, "expanded");
    assert!(app.expanded.get());
    // Reverse both transitions before they settle.
    app.hover.cross(false);
    wait(310);
    app.hover.cross(true);
    wait(650);
    assert!(app.expanded.get() && bunny.is_mapped());
    app.hover.cross(false);
    wait(900);
    assert!(!app.expanded.get() && bunny.is_mapped());
    assert_eq!(app.window.size(), initial.0);
    click(&app);
    assert!(bunny.is_mapped());
    tabs(&app);
    click(&app);
    assert_eq!((app.window.size(), app.window.position()), initial);
    app.planner.test_alarm();
    wait(1800);
    let banner = find(app.window.upcast_ref(), "alert")
        .unwrap()
        .downcast::<gtk::Label>()
        .unwrap();
    assert!(banner.text().contains("Tes pengingat"));
    assert!(!app.expanded.get());
    snapshot(&app, "alert");
    let dir = std::env::temp_dir().join(format!("lunette-gui-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let applied = Rc::new(Cell::new(false));
    let flag = applied.clone();
    preferences::open_in(
        &app.window,
        app.settings.borrow().clone(),
        dir.clone(),
        move |_| flag.set(true),
    );
    wait(300);
    let dialog = gtk::Window::list_toplevels()
        .into_iter()
        .find_map(|w| w.downcast::<gtk::Dialog>().ok())
        .unwrap();
    let toggle = find(dialog.upcast_ref(), "transparency")
        .unwrap()
        .downcast::<gtk::Switch>()
        .unwrap();
    let fill = find(dialog.upcast_ref(), "background_opacity")
        .unwrap()
        .downcast::<gtk::Scale>()
        .unwrap();
    let opacity = find(dialog.upcast_ref(), "opacity")
        .unwrap()
        .downcast::<gtk::Scale>()
        .unwrap();
    find(dialog.upcast_ref(), "preferences-tabs")
        .unwrap()
        .downcast::<gtk::Notebook>()
        .unwrap()
        .set_current_page(Some(1));
    wait(350);
    assert!(fill.is_mapped());
    fill.set_value(65.);
    wait(150);
    snapshot_window(dialog.upcast_ref(), "transparency");
    toggle.set_active(false);
    assert!(!fill.is_sensitive() && !opacity.is_sensitive());
    toggle.set_active(true);
    assert!(fill.is_sensitive() && opacity.is_sensitive());
    assert_eq!((fill.value(), opacity.value()), (65., 100.));
    toggle.set_active(false);
    dialog.response(gtk::ResponseType::Ok);
    wait(300);
    for _ in 0..20 {
        if !dialog.is_visible() {
            break;
        }
        wait(100);
    }
    assert!(applied.get());
    assert!(!dialog.is_visible());
    let path = dir.join("config.json");
    let saved = Config::parse(&fs::read_to_string(&path).unwrap());
    let mut expected = app.settings.borrow().clone();
    expected.0["transparency"] = false.into();
    expected.0["background_opacity"] = 65.into();
    assert_eq!(saved.0, expected.0);
    assert_eq!(saved.opacities(), (1., 1.));
    for _ in 0..2 {
        let applied = Rc::new(Cell::new(false));
        let flag = applied.clone();
        preferences::open_in(&app.window, saved.clone(), dir.clone(), move |_| {
            flag.set(true)
        });
        preferences::open_in(&app.window, saved.clone(), dir.clone(), move |_| {
            panic!("duplicate dialog")
        });
        wait(150);
        let dialogs: Vec<_> = gtk::Window::list_toplevels()
            .into_iter()
            .filter(|d| d.is_visible() && d.widget_name() == "preferences")
            .collect();
        assert_eq!(dialogs.len(), 1);
        dialogs[0]
            .downcast_ref::<gtk::Dialog>()
            .unwrap()
            .response(gtk::ResponseType::Ok);
        for _ in 0..30 {
            if applied.get() {
                break;
            }
            wait(100);
        }
        assert!(applied.get());
        app.build();
        wait(250);
    }
    let mut light = saved;
    light.0["transparency"] = true.into();
    light.0["background_opacity"] = 82.into();
    for ((key, _), hex) in config::COLORS.into_iter().zip(config::LIGHT) {
        light.0[key] = hex.into();
    }
    light.0["mascot_side"] = "Kanan".into();
    light.0["mascot_size"] = 52.into();
    app.settings.replace(light.clone());
    app.build();
    wait(550);
    let panel = find(app.window.upcast_ref(), "lunette").unwrap();
    assert_eq!(panel.allocated_height(), 30);
    check_right_peek(&panel, &find(app.window.upcast_ref(), "mascot").unwrap());
    check_arrow(&panel);
    app.hover.cross(true);
    wait(900);
    let window = app.window.upcast_ref();
    let pages = find(window, "pages")
        .unwrap()
        .downcast::<gtk::Stack>()
        .unwrap();
    assert_eq!(pages.visible_child_name().as_deref(), Some("home"));
    find(window, "nav-tasks")
        .unwrap()
        .downcast::<gtk::RadioButton>()
        .unwrap()
        .emit_clicked();
    wait(550);
    check_hints(window, true);
    check_arrow(&find(window, "lunette").unwrap());
    snapshot(&app, "light");
    // A saved theme may have identical foreground and background colors.
    let mut rose = light.clone();
    rose.0["background"] = "#DEAAAA".into();
    rose.0["foreground"] = "#DEAAAA".into();
    app.settings.replace(rose);
    app.build();
    wait(500);
    find(window, "nav-tasks")
        .unwrap()
        .downcast::<gtk::RadioButton>()
        .unwrap()
        .emit_clicked();
    wait(550);
    check_hints(window, true);
    snapshot(&app, "rose");
    let picture = dir.join("custom.png");
    let pix =
        gtk::gdk_pixbuf::Pixbuf::new(gtk::gdk_pixbuf::Colorspace::Rgb, true, 8, 32, 32).unwrap();
    pix.fill(0x4682b4ff);
    pix.savev(&picture, "png", &[]).unwrap();
    light.0["mascot_skin"] = "Gambar lokal".into();
    light.0["mascot_path"] = picture.to_str().unwrap().into();
    light.0["animations"] = false.into();
    app.settings.replace(light.clone());
    app.build();
    wait(800);
    snapshot(&app, "custom");
    fs::remove_file(picture).unwrap();
    app.hover.cross(false);
    wait(900);
    light.0["mascot_peek"] = false.into();
    app.settings.replace(light.clone());
    app.build();
    wait(400);
    assert!(!find(window, "mascot").unwrap().is_mapped());
    app.hover.cross(true);
    wait(700);
    assert!(find(window, "mascot").unwrap().is_mapped());
    light.0["mascot"] = false.into();
    app.settings.replace(light);
    app.build();
    wait(400);
    assert!(find(app.window.upcast_ref(), "mascot").is_none());
    fs::remove_file(path).unwrap();
    check_focus_recovery(&dir);
    fs::remove_dir(dir).unwrap();
    let temp = std::env::temp_dir().join(format!("lunette-smoke-{}", std::process::id()));
    let data = reminders::Data::load(&temp).unwrap();
    assert_eq!(data.note, "Pengujian");
    assert_eq!(data.tasks[0].title, "Demo");
    assert_eq!(data.tasks[1].due, None);
    fs::remove_file(temp.join("planner.json")).unwrap();
    let _ = fs::remove_file(temp.join("planner.bak"));
    fs::remove_dir(temp).unwrap();
}

fn find(widget: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if widget.widget_name() == name {
        return Some(widget.clone());
    }
    widget
        .downcast_ref::<gtk::Container>()?
        .children()
        .iter()
        .find_map(|w| find(w, name))
}
fn tabs(app: &Rc<App>) {
    let window = app.window.upcast_ref::<gtk::Widget>();
    let control = |id: &str| find(window, id).unwrap();
    let stack = control("pages").downcast::<gtk::Stack>().unwrap();
    for page in ["tasks", "focus", "notes", "world"] {
        let tab = control(&format!("nav-{page}"))
            .downcast::<gtk::RadioButton>()
            .unwrap();
        tab.emit_clicked();
        wait(650);
        assert_eq!(stack.visible_child_name().as_deref(), Some(page));
        match page {
            "tasks" => {
                check_hints(window, false);
                control("task-title")
                    .downcast::<gtk::Entry>()
                    .unwrap()
                    .set_text("Demo");
                control("task-time")
                    .downcast::<gtk::Entry>()
                    .unwrap()
                    .set_text("+10");
                let title = control("task-title").downcast::<gtk::Entry>().unwrap();
                title.grab_focus();
                title.select_region(0, -1);
                wait(220);
                snapshot(app, "editing");
                control("primary")
                    .downcast::<gtk::Button>()
                    .unwrap()
                    .emit_clicked();
                for key in ["delete-task", "undo-delete"] {
                    control(key)
                        .downcast::<gtk::Button>()
                        .unwrap()
                        .emit_clicked();
                }
            }
            "focus" => {
                let start = control("focus-start").downcast::<gtk::Button>().unwrap();
                start.emit_clicked();
                wait(1200);
                assert_ne!(
                    control("countdown")
                        .downcast::<gtk::Label>()
                        .unwrap()
                        .text(),
                    "25:00"
                );
                start.emit_clicked();
            }
            "notes" => control("note-editor")
                .downcast::<gtk::TextView>()
                .unwrap()
                .buffer()
                .unwrap()
                .set_text("Pengujian"),
            _ => {}
        }
        wait(450);
        snapshot(app, page);
    }
    app.build();
    wait(550);
    assert!(find(window, "note-editor").is_some());
}

fn snapshot(app: &App, page: &str) {
    snapshot_window(&app.window, page);
}
fn snapshot_window(window: &gtk::Window, page: &str) {
    if let Some(dir) = std::env::var_os("LUNETTE_TEST_IMAGES") {
        use gtk::gdk::prelude::*;
        let (w, h) = window.size();
        let pix = window.window().unwrap().pixbuf(0, 0, w, h).unwrap();
        pix.savev(
            std::path::PathBuf::from(dir).join(format!("{page}.png")),
            "png",
            &[],
        )
        .unwrap();
    }
}

// Only opt in under dbus-run-session, never claim the desktop's real names.
fn panel_bridge(app: &Rc<App>) {
    use gtk::gio;
    app.connect_panel();
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
    let id = gio::bus_own_name_on_connection(
        &bus,
        "io.github.lunette.Cinnamon",
        gio::BusNameOwnerFlags::NONE,
        |_, _| {},
        |_, _| {},
    );
    wait(500);
    assert!(app.docked.get() && !app.window.is_visible());
    let actions = gio::DBusActionGroup::get(
        &bus,
        Some("io.github.lunette.Desktop"),
        "/io/github/lunette/Panel",
    );
    actions.list_actions();
    wait(450);
    assert!(actions.has_action("center"));
    assert_eq!(
        actions.action_state("track").unwrap(),
        app.track.state().unwrap()
    );
    assert!(!find(app.window.upcast_ref(), "drag-handle")
        .unwrap()
        .is_visible());
    assert!(actions.has_action("meter-visible"));
    actions.activate_action("meter-visible", Some(&true.to_variant()));
    wait(600);
    let levels = || {
        actions
            .action_state("bands")
            .unwrap()
            .get::<Vec<u8>>()
            .unwrap()
    };
    assert_eq!(levels().len(), 7);
    if std::env::var_os("LUNETTE_TEST_PCM").is_some() {
        assert!(levels().iter().any(|n| *n > 0));
        let first = levels();
        wait(320);
        assert_ne!(first, levels());
    }
    actions.activate_action("meter-visible", Some(&false.to_variant()));
    wait(300);
    assert!(levels().is_empty());
    let point = (400i32, 8i32).to_variant();
    actions.activate_action("toggle", Some(&point));
    wait(800);
    assert!(app.expanded.get() && app.window.is_visible());
    actions.activate_action("toggle", Some(&point));
    wait(600);
    assert!(!app.window.is_visible());
    gio::bus_unown_name(id);
    wait(600);
    assert!(!app.docked.get() && app.window.is_visible());
}

fn check_hints(window: &gtk::Widget, light: bool) {
    for id in ["task-title", "task-time"] {
        let field = find(window, id).unwrap();
        let color = field
            .style_context()
            .lookup_color("placeholder_text_color")
            .unwrap();
        assert!((color.red() - color.blue()).abs() < 0.12, "{id}: {color:?}");
        assert_eq!(color.green() < 0.5, light);
    }
}

fn check_focus_recovery(dir: &std::path::Path) {
    let config = Config::parse(r#"{"resume_focus":true}"#);
    let mount = || {
        let p = planner::Planner::new(dir.to_owned());
        let row = || gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let body = row();
        p.mount(&row(), &body, &row(), &config);
        (p, body)
    };
    let file = dir.join("planner.json");
    let (p, body) = mount();
    let start = find(body.upcast_ref(), "focus-start")
        .unwrap()
        .downcast::<gtk::Button>()
        .unwrap();
    start.emit_clicked();
    wait(1100);
    start.emit_clicked();
    let paused = p.session().unwrap();
    assert!(paused.2 >= 1_000_000);
    assert!(p.flush());
    drop(p);
    let (p, body) = mount();
    assert_eq!(p.session(), Some(paused));
    let start = find(body.upcast_ref(), "focus-start")
        .unwrap()
        .downcast::<gtk::Button>()
        .unwrap();
    assert_eq!(start.label().as_deref(), Some("Lanjut"));
    fs::write(&file, "{").unwrap();
    start.emit_clicked();
    wait(100);
    assert!(!p.flush());
    assert_eq!(fs::read_to_string(&file).unwrap(), "{");
    fs::remove_file(&file).unwrap();
    assert!(p.retry_failed());
    assert!(reminders::Data::load(dir).unwrap().session.unwrap().2 > paused.2);
    fs::remove_file(file).unwrap();
    fs::remove_file(dir.join("planner.bak")).unwrap();
}
