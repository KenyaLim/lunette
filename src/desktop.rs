//! Run separately on a graphical desktop with cargo test --release -- --ignored --nocapture.
use super::*;
use std::time::Instant;

fn wait(ms: u64) {
    let loop_ = glib::MainLoop::new(None, false);
    let done = loop_.clone();
    glib::timeout_add_local_once(Duration::from_millis(ms), move || done.quit());
    loop_.run();
}
fn cpu_ticks() -> u64 {
    let raw = fs::read_to_string("/proc/self/stat").unwrap();
    raw.rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .skip(11)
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
    let before = cpu_ticks();
    wait(if std::env::var_os("LUNETTE_QUICK_TEST").is_some() {
        1200
    } else {
        15000
    });
    let cpu = (cpu_ticks() - before) as f64 / ticks;
    let elapsed = now.elapsed().as_secs_f64();
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let peak = status.lines().find(|s| s.starts_with("VmHWM:")).unwrap();
    println!(
        "{mode}: {:?} at {:?}, {elapsed:.3}s elapsed, {cpu:.3}s CPU, {peak}",
        app.window.size(),
        app.window.position()
    );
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
    measure(&app, "compact");
    let header_time = find(app.window.upcast_ref(), "header-time").unwrap();
    assert!(!header_time.is_visible());
    let bunny = find(app.window.upcast_ref(), "mascot").unwrap();
    let panel = find(app.window.upcast_ref(), "lunette").unwrap();
    assert!(bunny.allocation().y() >= panel.allocated_height());
    snapshot(&app, "compact");
    find(app.window.upcast_ref(), "mascot")
        .unwrap()
        .downcast::<gtk::Button>()
        .unwrap()
        .emit_clicked();
    wait(230);
    assert!(!app.expanded.get());
    snapshot(&app, "jump");
    click(&app);
    assert!(app.window.size().1 > (initial.0).1);
    assert!(header_time.is_visible());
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
    assert_eq!(saved.0, app.settings.borrow().0);
    let mut light = saved;
    for ((key, _), hex) in config::COLORS.into_iter().zip(config::LIGHT) {
        light.0[key] = hex.into();
    }
    light.0["mascot_side"] = "Kanan".into();
    light.0["mascot_size"] = 52.into();
    app.settings.replace(light.clone());
    app.build();
    wait(550);
    click(&app);
    snapshot(&app, "light");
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
    light.0["mascot"] = false.into();
    app.settings.replace(light);
    app.build();
    wait(400);
    assert!(find(app.window.upcast_ref(), "mascot").is_none());
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
    let temp = std::env::temp_dir().join(format!("lunette-smoke-{}", std::process::id()));
    let data = reminders::Data::load(&temp).unwrap();
    assert_eq!(data.note, "Pengujian");
    assert_eq!(data.tasks[0].title, "Demo");
    assert_eq!(data.tasks[1].due, None);
    fs::remove_file(temp.join("planner.json")).unwrap();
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
    let stack = control("tabs")
        .downcast::<gtk::StackSwitcher>()
        .unwrap()
        .stack()
        .unwrap();
    for page in ["tasks", "focus", "notes", "world"] {
        stack.set_visible_child_name(page);
        wait(650);
        match page {
            "tasks" => {
                control("task-title")
                    .downcast::<gtk::Entry>()
                    .unwrap()
                    .set_text("Demo");
                control("task-time")
                    .downcast::<gtk::Entry>()
                    .unwrap()
                    .set_text("+10");
                control("primary")
                    .downcast::<gtk::Button>()
                    .unwrap()
                    .emit_clicked();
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
    if let Some(dir) = std::env::var_os("LUNETTE_TEST_IMAGES") {
        use gtk::gdk::prelude::*;
        let (w, h) = app.window.size();
        let pix = app.window.window().unwrap().pixbuf(0, 0, w, h).unwrap();
        pix.savev(
            std::path::PathBuf::from(dir).join(format!("{page}.png")),
            "png",
            &[],
        )
        .unwrap();
    }
}
