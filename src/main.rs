mod config;
mod media;
mod metrics;
mod preferences;
mod style;
mod widgets;

use config::Config;
use gtk::{gdk, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    fs,
    rc::Rc,
    time::Duration,
};
use widgets::{button, Tiles};

struct App {
    window: gtk::Window,
    settings: RefCell<Config>,
    expanded: Cell<bool>,
    provider: gtk::CssProvider,
    clock: RefCell<Option<glib::SourceId>>,
    refresh: RefCell<Option<glib::SourceId>>,
}

impl App {
    fn place(&self, width: i32, height: i32) {
        let c = self.settings.borrow();
        let display = self.window.display();
        let index = c.n("monitor");
        let monitor = if (0..display.n_monitors()).contains(&index) {
            display.monitor(index)
        } else {
            display.primary_monitor().or_else(|| display.monitor(0))
        };
        if let Some(m) = monitor {
            let r = m.workarea();
            let (x, y) = c.place((r.x(), r.y(), r.width(), r.height()), width, height);
            self.window.move_(x, y);
        }
    }

    // Realign every tick so delays and suspend do not cause lasting drift.
    fn tick(self: &Rc<Self>, toggle: gtk::Button, tiles: Rc<Tiles>, arrow: &'static str) {
        let c = self.settings.borrow();
        let fmt = c.s("clock_format");
        let mut delay = 1000;
        if let Ok(now) = glib::DateTime::now_local() {
            tiles.date(&now);
            if let Ok(label) = now.format(fmt) {
                toggle.set_label(&format!("{label}   {arrow}"));
            }
            let period = if fmt.contains("%S") { 1000 } else { 60000 };
            delay = period - (now.seconds() * 1000.) as u64 % period;
        }
        let weak = Rc::downgrade(self);
        self.clock.replace(Some(glib::timeout_add_local_once(
            Duration::from_millis(delay),
            move || {
                if let Some(app) = weak.upgrade() {
                    app.tick(toggle, tiles, arrow);
                }
            },
        )));
    }

    fn build(self: &Rc<Self>) {
        for id in [self.clock.take(), self.refresh.take()]
            .into_iter()
            .flatten()
        {
            id.remove();
        }
        let c = self.settings.borrow();
        let expanded = self.expanded.get();
        let window = &self.window;
        self.provider
            .load_from_data(style::css(&c).as_bytes())
            .expect("built-in CSS");
        window.set_keep_above(c.0["always_on_top"] == true);
        window.set_opacity(c.n("opacity") as f64 / 100.);
        if let Some(old) = window.child() {
            window.remove(&old);
        }
        let panel = gtk::Box::new(gtk::Orientation::Vertical, 6);
        panel.set_widget_name("lunette");
        window.add(&panel);
        let toggle = gtk::Button::new();
        toggle.set_widget_name("toggle");
        toggle.set_tooltip_text(Some(if expanded {
            "Tutup panel"
        } else {
            "Buka panel"
        }));
        toggle.set_size_request(
            c.n(if expanded { "expanded_width" } else { "width" }),
            c.n("height"),
        );
        let weak = Rc::downgrade(self);
        toggle.connect_clicked(move |_| {
            if let Some(app) = weak.upgrade() {
                app.expanded.set(!expanded);
                app.build();
            }
        });
        panel.add(&toggle);
        let keys = c.keys();
        let mut tiles = Tiles::default();
        if expanded {
            for key in &keys {
                tiles.add(key, &panel);
            }
            let footer = gtk::Box::new(gtk::Orientation::Horizontal, 14);
            footer.set_halign(gtk::Align::Center);
            footer.set_margin_bottom(6);
            let weak = Rc::downgrade(self);
            footer.add(&button(
                "preferences-system-symbolic",
                "Preferensi",
                move || {
                    if let Some(app) = weak.upgrade() {
                        let weak = weak.clone();
                        preferences::open(
                            &app.window,
                            app.settings.borrow().clone(),
                            move |next| {
                                if let Some(app) = weak.upgrade() {
                                    app.settings.replace(next);
                                    app.build();
                                }
                            },
                        );
                    }
                },
            ));
            footer.add(&button(
                "application-exit-symbolic",
                "Keluar",
                gtk::main_quit,
            ));
            panel.add(&footer);
        }
        let tiles = Rc::new(tiles);
        let arrow = if expanded { "⌃" } else { "⌄" };
        if keys.contains(&"clock") {
            self.tick(toggle, tiles.clone(), arrow);
        } else {
            toggle.set_label(&format!("Lunette   {arrow}"));
        }
        if tiles.live() {
            tiles.refresh();
            self.refresh.replace(Some(glib::timeout_add_seconds_local(
                c.n("refresh") as u32,
                move || {
                    tiles.refresh();
                    glib::ControlFlow::Continue
                },
            )));
        }
        window.resize(1, 1);
        window.show_all();
        let (_, size) = panel.preferred_size();
        self.place(size.width, size.height);
    }
}

fn main() {
    let dir = config::directory();
    let settings = Config::parse(&fs::read_to_string(dir.join("config.json")).unwrap_or_default());
    let custom = fs::read(dir.join("custom.css")).ok();
    let _app = start(settings, custom);
    gtk::main();
}

fn start(settings: Config, custom: Option<Vec<u8>>) -> Rc<App> {
    if gtk::init().is_err() {
        eprintln!("Display GTK tidak tersedia. Jalankan dari sesi desktop X11.");
        std::process::exit(1);
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Lunette");
    window.set_decorated(false);
    window.set_resizable(false);
    window.set_skip_taskbar_hint(true);
    window.set_skip_pager_hint(true);
    window.set_type_hint(gdk::WindowTypeHint::Utility);
    let screen = gdk::Screen::default().unwrap();
    if screen.is_composited() {
        if let Some(visual) = screen.rgba_visual() {
            window.set_visual(Some(&visual));
            window.set_app_paintable(true);
        }
    }
    let provider = gtk::CssProvider::new();
    gtk::StyleContext::add_provider_for_screen(&screen, &provider, 600);
    if let Some(data) = custom {
        let css = gtk::CssProvider::new();
        match css.load_from_data(&data) {
            Ok(()) => gtk::StyleContext::add_provider_for_screen(&screen, &css, 601),
            Err(error) => eprintln!("custom.css: {error}"),
        }
    }
    let app = Rc::new(App {
        window,
        settings: RefCell::new(settings),
        expanded: Cell::new(false),
        provider,
        clock: RefCell::default(),
        refresh: RefCell::default(),
    });
    app.window.connect_destroy(|_| gtk::main_quit());
    let weak = Rc::downgrade(&app);
    app.window.connect_size_allocate(move |_, r| {
        if let Some(app) = weak.upgrade() {
            app.place(r.width(), r.height());
        }
    });
    let weak = Rc::downgrade(&app);
    screen.connect_monitors_changed(move |_| {
        if let Some(app) = weak.upgrade() {
            let (w, h) = app.window.size();
            app.place(w, h);
        }
    });
    app.build();
    app
}

#[cfg(test)]
mod desktop;
