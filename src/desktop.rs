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
    wait(15000);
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
    let panel = app.window.child().unwrap().downcast::<gtk::Box>().unwrap();
    let toggle = panel
        .children()
        .into_iter()
        .find(|item| item.widget_name() == "toggle")
        .unwrap()
        .downcast::<gtk::Button>()
        .unwrap();
    toggle.emit_clicked();
    wait(1500);
}
#[test]
#[ignore = "requires an X11 desktop"]
fn desktop_smoke() {
    let app = start(Config::parse("{}"), None);
    wait(1500);
    let initial = (app.window.size(), app.window.position());
    measure(&app, "compact");
    click(&app);
    assert!(app.window.size().1 > (initial.0).1);
    measure(&app, "expanded");
    click(&app);
    assert_eq!((app.window.size(), app.window.position()), initial);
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
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
