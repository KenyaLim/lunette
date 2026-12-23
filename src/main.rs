mod art;
mod calendar;
mod config;
mod focus;
mod mascot;
mod media;
mod metrics;
mod planner;
mod preferences;
mod reminders;
mod spectrum;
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
    planner: Rc<planner::Planner>,
    window: gtk::Window,
    settings: RefCell<Config>,
    expanded: Cell<bool>,
    provider: gtk::CssProvider,
    clock: RefCell<Option<glib::SourceId>>,
    timers: RefCell<Vec<glib::SourceId>>,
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
    fn tick(self: &Rc<Self>, toggle: gtk::Label, tiles: Rc<Tiles>) {
        let c = self.settings.borrow();
        let fmt = c.s("clock_format");
        let mut delay = 1000;
        if let Ok(now) = glib::DateTime::now_local() {
            tiles.date(&now);
            if let Ok(label) = now.format(fmt) {
                toggle.set_text(&label);
            }
            let period = if fmt.contains("%S") { 1000 } else { 60000 };
            delay = period - (now.seconds() * 1000.) as u64 % period;
        }
        let weak = Rc::downgrade(self);
        self.clock.replace(Some(glib::timeout_add_local_once(
            Duration::from_millis(delay),
            move || {
                if let Some(app) = weak.upgrade() {
                    app.tick(toggle, tiles);
                }
            },
        )));
    }

    fn set_live(&self, tiles: &Rc<Tiles>, open: bool) {
        for id in self.timers.borrow_mut().drain(..) {
            id.remove();
        }
        if !open {
            return;
        }
        let c = self.settings.borrow();
        if tiles.live() {
            let tiles = tiles.clone();
            tiles.refresh();
            self.timers
                .borrow_mut()
                .push(glib::timeout_add_seconds_local(
                    c.n("refresh") as u32,
                    move || {
                        tiles.refresh();
                        glib::ControlFlow::Continue
                    },
                ));
        }
        if let Some(agenda) = tiles.agenda.clone() {
            agenda.on_open();
            self.timers
                .borrow_mut()
                .push(glib::timeout_add_seconds_local(
                    c.n("calendar_minutes") as u32 * 60,
                    move || {
                        agenda.refresh();
                        glib::ControlFlow::Continue
                    },
                ));
        }
    }

    fn build(self: &Rc<Self>) {
        if let Some(id) = self.clock.take() {
            id.remove();
        }
        let mut effective = self.settings.borrow().clone();
        if gtk::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations()) {
            effective.0["animations"] = false.into();
        }
        let c = &effective;
        let expanded = self.expanded.get();
        let window = &self.window;
        self.provider
            .load_from_data(style::css(&c).as_bytes())
            .expect("built-in CSS");
        window.set_keep_above(c.0["always_on_top"] == true);
        window.set_opacity(c.n("opacity") as f64 / 100.);
        self.planner.detach();
        let startup = window.child().is_none();
        if let Some(old) = window.child() {
            window.remove(&old);
        }
        let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
        panel.set_widget_name("lunette");
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        window.add(&root);
        root.add(&panel);
        // Transparent space beside the hanging mascot should pass clicks to X11.
        let weak_window = window.downgrade();
        root.connect_size_allocate(move |root, _| {
            if let Some(window) = weak_window.upgrade() {
                let rects: Vec<_> = root
                    .children()
                    .iter()
                    .map(|child| {
                        let a = child.allocation();
                        gtk::cairo::RectangleInt::new(a.x(), a.y(), a.width(), a.height())
                    })
                    .collect();
                window.input_shape_combine_region(Some(&gtk::cairo::Region::create_rectangles(
                    &rects,
                )));
            }
        });
        let toggle = gtk::Button::new();
        toggle.set_widget_name("toggle");
        toggle.set_size_request(c.n("width"), c.n("height"));
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        header.set_halign(gtk::Align::Center);
        toggle.add(&header);
        let time = gtk::Label::new(Some("Lunette"));
        time.set_no_show_all(true);
        time.set_widget_name("header-time");
        header.add(&time);
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        bar.set_halign(gtk::Align::Center);
        bar.add(&toggle);
        panel.add(&bar);
        let width = gtk::Revealer::new();
        let height = gtk::Revealer::new();
        width.set_transition_type(gtk::RevealerTransitionType::SlideRight);
        height.set_transition_type(if c.s("position").starts_with("bottom") {
            gtk::RevealerTransitionType::SlideUp
        } else {
            gtk::RevealerTransitionType::SlideDown
        });
        for r in [&height, &width] {
            r.set_transition_duration(c.duration(350));
            r.set_reveal_child(expanded);
        }
        panel.add(&width);
        width.add(&height);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
        body.set_size_request(c.n("expanded_width"), -1);
        height.add(&body);
        let home = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let keys = c.keys();
        let mut tiles = Tiles::default();
        tiles.mascot = mascot::Mascot::new(c, startup);
        if let Some(m) = &tiles.mascot {
            if c.s("mascot_side") == "Bawah" {
                m.button.set_halign(gtk::Align::Center);
                root.add(&m.button);
            } else {
                bar.add(&m.button);
            }
            if c.s("mascot_side") == "Kiri" {
                bar.reorder_child(&m.button, 0);
            }
        }
        for key in &keys {
            tiles.add(key, &home, &c);
        }
        let compact = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        compact.set_no_show_all(true);
        if let Some(m) = &tiles.music {
            if c.0["compact_music"] == true {
                compact.add(&m.summary);
                header.add(&compact);
            }
        }
        self.planner.mount(&header, &body, &home, &c);
        let arrow = gtk::Image::new();
        arrow.set_no_show_all(true);
        header.add(&arrow);
        let summary = tiles
            .music
            .as_ref()
            .filter(|_| c.0["compact_music"] == true)
            .map(|m| m.summary.clone());
        if let Some(summary) = &summary {
            let icon = arrow.clone();
            let weak = Rc::downgrade(self);
            summary.connect_reveal_child_notify(move |s| {
                if let Some(app) = weak.upgrade() {
                    icon.set_visible(app.expanded.get() || !s.reveals_child());
                }
            });
        }
        let header_time = time.clone();
        let clock_enabled = keys.contains(&"clock");
        let duration = c.duration(350) as u64;
        let weak = Rc::downgrade(self);
        let reveal = move |open: bool| {
            header_time.set_visible(open && clock_enabled);
            arrow.set_visible(open || !summary.as_ref().is_some_and(|s| s.reveals_child()));
            compact.set_visible(!open);
            width.set_no_show_all(!open);
            if open {
                width.show_all();
            } else if width.is_visible() {
                // Complete the shrink even when X11 throttles GTK frame callbacks.
                let weak = weak.clone();
                let outer = width.downgrade();
                glib::timeout_add_local_once(Duration::from_millis(duration + 20), move || {
                    if let (Some(app), Some(outer)) = (weak.upgrade(), outer.upgrade()) {
                        if !app.expanded.get() {
                            outer.hide();
                            app.window.resize(1, 1);
                        }
                    }
                });
            }
            width.set_reveal_child(open);
            height.set_reveal_child(open);
            arrow.set_from_icon_name(
                Some(if open {
                    "pan-up-symbolic"
                } else {
                    "pan-down-symbolic"
                }),
                gtk::IconSize::Menu,
            );
        };
        reveal(expanded);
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
                    preferences::open(&app.window, app.settings.borrow().clone(), move |next| {
                        if let Some(app) = weak.upgrade() {
                            app.settings.replace(next);
                            app.build();
                        }
                    });
                }
            },
        ));
        footer.add(&button(
            "application-exit-symbolic",
            "Keluar",
            gtk::main_quit,
        ));
        body.add(&footer);
        let tiles = Rc::new(tiles);
        if keys.contains(&"clock") {
            self.tick(time, tiles.clone());
        }
        self.set_live(&tiles, expanded);
        let weak = Rc::downgrade(self);
        toggle.set_tooltip_text(Some("Buka / tutup Lunette"));
        toggle.connect_clicked(move |_| {
            if let Some(app) = weak.upgrade() {
                let open = !app.expanded.get();
                app.expanded.set(open);
                if let Some(m) = &tiles.mascot {
                    m.activity();
                }
                reveal(open);
                app.set_live(&tiles, open);
            }
        });
        window.resize(1, 1);
        window.show_all();
        let (_, size) = root.preferred_size();
        self.place(size.width, size.height);
    }
}

fn main() {
    let dir = config::directory();
    let settings = Config::load(&fs::read_to_string(dir.join("config.json")).unwrap_or_default());
    let custom = fs::read(dir.join("custom.css")).ok();
    let app = start(settings, custom);
    gtk::main();
    app.planner.flush();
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
    #[cfg(not(test))]
    let dir = config::directory();
    #[cfg(test)]
    let dir = std::env::temp_dir().join(format!("lunette-smoke-{}", std::process::id()));
    let app = Rc::new(App {
        planner: planner::Planner::new(dir),
        window,
        settings: RefCell::new(settings),
        expanded: Cell::new(false),
        provider,
        clock: RefCell::default(),
        timers: RefCell::default(),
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
