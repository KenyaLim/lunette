mod art;
mod calendar;
mod config;
mod events;
mod focus;
mod hover;
mod i18n;
mod icons;
mod mascot;
mod media;
mod metrics;
mod panel;
mod placement;
mod planner;
mod platform;
mod preferences;
mod reminders;
mod spectrum;
mod storage;
mod style;
mod theme;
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
    drag: placement::Drag,
    #[cfg(test)]
    dir: std::path::PathBuf,
    writer: Rc<config::Writer>,
    docked: Cell<bool>,
    grip: RefCell<Option<gtk::EventBox>>,
    island: glib::WeakRef<gtk::Box>,
    bands: gtk::gio::SimpleAction,
    panel_visible: Cell<bool>,
    meter: RefCell<Option<std::rc::Weak<spectrum::Meter>>>,
    anchor: Cell<Option<(i32, i32)>>,
    play: RefCell<glib::WeakRef<gtk::Button>>,
    music: RefCell<std::rc::Weak<media::Music>>,
    track: gtk::gio::SimpleAction,
    lease: RefCell<Option<gtk::gio::SimpleAction>>,
    hover: Rc<hover::Hover>,
    planner: Rc<planner::Planner>,
    window: gtk::Window,
    settings: RefCell<Config>,
    expanded: Cell<bool>,
    provider: gtk::CssProvider,
    theme_timer: Cell<Option<glib::SourceId>>,
    clock: RefCell<Option<glib::SourceId>>,
    timers: RefCell<Vec<glib::SourceId>>,
}

impl App {
    // Keep the island itself centered even with a mascot outside its right edge.
    fn island_width(&self, width: i32) -> i32 {
        self.island
            .upgrade()
            .map(|p| p.allocated_width())
            .filter(|&w| w > 1 && w <= width)
            .unwrap_or(width)
    }
    fn place(&self, width: i32, height: i32) {
        let c = self.settings.borrow();
        let display = self.window.display();
        if self.drag.active() {
            return;
        }
        if let Some((px, py)) = self.anchor.get() {
            if let Some(m) = display.monitor_at_point(px, py) {
                let r = m.workarea();
                let x = px
                    .saturating_sub(self.island_width(width) / 2)
                    .clamp(r.x(), r.x() + (r.width() - width).max(0));
                let y = if py < r.y() + r.height() / 2 {
                    r.y()
                } else {
                    r.y() + (r.height() - height).max(0)
                };
                self.window.move_(x, y);
                return;
            }
        }
        let index = c.n("monitor");
        let monitor = if (0..display.n_monitors()).contains(&index) {
            display.monitor(index)
        } else {
            display.primary_monitor().or_else(|| display.monitor(0))
        };
        if let Some(m) = monitor {
            let r = m.workarea();
            let anchor_width = if c.s("position").ends_with("center") {
                self.island_width(width)
            } else {
                width
            };
            let (x, y) = c.place((r.x(), r.y(), r.width(), r.height()), anchor_width, height);
            let x = x.min(r.x() + (r.width() - width).max(0));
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
            agenda.check(60);
            let interval = c.n("calendar_minutes") as i64 * 60;
            self.timers
                .borrow_mut()
                .push(glib::timeout_add_seconds_local(30, move || {
                    agenda.check(interval);
                    glib::ControlFlow::Continue
                }));
        }
    }

    fn preferences(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let base = self.settings.borrow().clone();
        preferences::open(
            &self.window,
            base.clone(),
            self.writer.clone(),
            move |next| {
                if let Some(app) = weak.upgrade() {
                    config::merge(&mut app.settings.borrow_mut(), &base, &next);
                    app.build();
                }
            },
        );
    }
    fn restyle(&self) {
        let mut c = self.settings.borrow().clone();
        theme::resolve(&mut c);
        if gtk::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations()) {
            c.0["animations"] = false.into();
        }
        let _ = self.provider.load_from_data(style::css(&c).as_bytes());
    }
    fn build(self: &Rc<Self>) {
        if let Some(id) = self.clock.take() {
            id.remove();
        }
        let mut effective = self.settings.borrow().clone();
        if gtk::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations()) {
            effective.0["animations"] = false.into();
        }
        if let Some(id) = self.theme_timer.take() {
            id.remove();
        }
        theme::resolve(&mut effective);
        if effective.s("theme_mode") == "Jadwal" {
            let weak = Rc::downgrade(self);
            let mut last = effective.s("background").to_string();
            self.theme_timer
                .set(Some(glib::timeout_add_seconds_local(30, move || {
                    let Some(a) = weak.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    let mut c = a.settings.borrow().clone();
                    theme::resolve(&mut c);
                    if c.s("background") != last {
                        last = c.s("background").into();
                        a.restyle();
                    }
                    glib::ControlFlow::Continue
                })));
        }
        if effective.s("profile") == "Power Saver" {
            effective.0["breath"] = false.into();
            effective.0["blink"] = false.into();
            effective.0["refresh"] = effective.n("refresh").max(10).into();
        }
        let c = &effective;
        let expanded = self.expanded.get();
        let window = &self.window;
        if let Err(e) = self.provider.load_from_data(style::css(c).as_bytes()) {
            eprintln!("CSS: {e}");
        }
        window.set_keep_above(c.0["always_on_top"] == true);
        window.set_opacity(c.opacities().1);
        self.planner.detach();
        let startup = window.child().is_none();
        if let Some(old) = window.child() {
            window.remove(&old);
        }
        let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
        panel.set_widget_name("lunette");
        self.island.set(Some(&panel));
        let right = c.s("mascot_side") == "Kanan";
        let root = gtk::Box::new(
            if right {
                gtk::Orientation::Horizontal
            } else {
                gtk::Orientation::Vertical
            },
            0,
        );
        window.add(&root);
        root.add(&panel);
        // Transparent space beside the hanging mascot should pass clicks to X11.
        let weak_window = window.downgrade();
        root.connect_size_allocate(move |root, _| {
            if let Some(window) = weak_window.upgrade() {
                if window.window().is_some_and(|win| win.is_pass_through()) {
                    return;
                }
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
        // Reserve the arrow hit area and spacing within the configured width.
        let arrow = gtk::Button::new();
        arrow.set_widget_name("toggle-arrow");
        arrow.set_size_request(30, -1);
        toggle.set_size_request(c.n("width") - 32, c.n("height"));
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        header.set_halign(gtk::Align::Center);
        toggle.add(&header);
        let time = gtk::Label::new(Some("Lunette"));
        time.set_no_show_all(true);
        time.set_widget_name("header-time");

        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);

        let grip = self.drag_handle();
        bar.add(&grip);
        self.grip.replace(Some(grip));
        bar.pack_start(&toggle, true, true, 0);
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
            r.set_reveal_child(expanded);
        }
        panel.add(&width);
        width.add(&height);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
        body.set_size_request(c.n("expanded_width"), -1);
        body.set_widget_name("panel-body");
        height.add(&body);
        let home = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let keys = c.keys();
        let mut tiles = Tiles::default();
        tiles.mascot = mascot::Mascot::new(c, startup);
        let buddy = gtk::Revealer::new();
        // Collapse both axes together so side-mounted Mimi never reserves her
        // full height on the first or last frame of the transition.
        let side = gtk::Revealer::new();
        buddy.set_transition_type(gtk::RevealerTransitionType::SlideDown);
        buddy.set_transition_duration(c.duration(250));
        side.set_transition_duration(c.duration(250));
        if let Some(m) = &tiles.mascot {
            buddy.add(&m.button);
            if right {
                m.join_right_edge(&panel);
                buddy.set_transition_type(gtk::RevealerTransitionType::SlideRight);
                buddy.set_valign(gtk::Align::Start);
                root.add(&buddy);
            } else if c.s("mascot_side") == "Bawah" {
                buddy.set_halign(gtk::Align::Center);
                root.add(&buddy);
            } else {
                side.set_transition_type(gtk::RevealerTransitionType::SlideLeft);
                side.add(&buddy);
                bar.add(&side);
                bar.reorder_child(&side, 0);
            }
        }
        for key in &keys {
            tiles.add(key, &home, &c);
        }
        let pages = gtk::Stack::new();
        pages.set_homogeneous(false);
        pages.set_interpolate_size(true);
        pages.set_transition_type(gtk::StackTransitionType::Crossfade);
        pages.set_transition_duration(c.duration(225));
        self.meter.replace(
            tiles
                .music
                .as_ref()
                .and_then(|m| m.meter.as_ref())
                .filter(|_| c.0["compact_visualizer"] == true)
                .map(Rc::downgrade),
        );
        self.sync_panel_meter();
        self.track.set_state(&"".to_variant());
        if let Some(m) = &tiles.music {
            self.music.replace(Rc::downgrade(m));
            self.play.replace(m.play.downgrade());
            m.panel.replace(Some(self.track.clone()));
            let weak = Rc::downgrade(self);
            m.bind_transport(move |name| {
                if let Some(a) = weak.upgrade() {
                    let mut next = a.settings.borrow().clone();
                    next.0["preferred_player"] = name.into();
                    a.persist(next);
                }
            });
        }
        let compact = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let details = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        details.add(&time);
        time.set_visible(keys.contains(&"clock"));
        // The arrow stays inside the island. Mimi has a separate hit area outside it.
        let chevron = gtk::Image::new();
        chevron.set_widget_name("chevron");
        arrow.add(&chevron);
        bar.pack_end(&arrow, false, false, 0);
        if let Some(m) = tiles
            .music
            .as_ref()
            .filter(|_| c.0["compact_music"] == true)
        {
            compact.add(&m.summary);
        }
        pages.add_named(&compact, "compact");
        pages.add_named(&details, "details");
        pages.show_all();
        header.add(&pages);
        self.planner.alerts.pages.replace(pages.downgrade());
        self.planner
            .alerts
            .mascot
            .replace(tiles.mascot.as_ref().map(Rc::downgrade).unwrap_or_default());
        self.planner.mount(&header, &body, &home, &c);
        // Give the panel room horizontally before the contents unfold.
        // On collapse, tuck the contents away first.
        let full = c.duration(350);
        let quick = c.duration(265);
        let duration = full as u64;
        let content = body.style_context();
        let weak = Rc::downgrade(self);
        let closing = Rc::new(Cell::new(None::<glib::SourceId>));
        let arrow_button = arrow.clone();
        let reveal = move |open: bool| {
            let (icon, hint) = if open {
                ("pan-up-symbolic", crate::i18n::tr("Tutup panel"))
            } else {
                ("pan-down-symbolic", crate::i18n::tr("Buka panel"))
            };
            chevron.set_from_icon_name(Some(icon), gtk::IconSize::Menu);
            arrow_button.set_tooltip_text(Some(hint));
            if let Some(id) = closing.take() {
                id.remove();
            }
            width.set_transition_duration(if open { quick } else { full });
            height.set_transition_duration(if open { full } else { quick });
            if open {
                content.add_class("open");
            } else {
                content.remove_class("open");
            }
            pages.set_visible_child_name(if open { "details" } else { "compact" });
            width.set_no_show_all(!open);
            if open {
                width.show_all();
            } else if width.is_visible() {
                // Complete the shrink even when X11 throttles GTK frame callbacks.
                let weak = weak.clone();
                let outer = width.downgrade();
                let timer = closing.clone();
                closing.set(Some(glib::timeout_add_local_once(
                    Duration::from_millis(duration + 20),
                    move || {
                        timer.take();
                        if let (Some(app), Some(outer)) = (weak.upgrade(), outer.upgrade()) {
                            if !app.expanded.get() {
                                outer.hide();
                                app.window.resize(1, 1);
                            }
                        }
                    },
                )));
            }
            width.set_reveal_child(open);
            height.set_reveal_child(open);
        };
        reveal(expanded);
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        footer.set_halign(gtk::Align::Center);
        footer.set_margin_bottom(6);
        let weak = Rc::downgrade(self);
        footer.add(&button(
            "preferences-system-symbolic",
            crate::i18n::tr("Preferensi"),
            move || {
                if let Some(app) = weak.upgrade() {
                    app.preferences();
                }
            },
        ));
        let weak = Rc::downgrade(self);
        let reset = button(
            "go-home-symbolic",
            "Kembalikan posisi mengambang ke tengah atas",
            move || {
                if let Some(a) = weak.upgrade() {
                    a.update_position(-1, 0, 8);
                }
            },
        );
        reset.set_widget_name("reset-position");
        footer.add(&reset);
        footer.add(&button(
            "application-exit-symbolic",
            crate::i18n::tr("Keluar"),
            gtk::main_quit,
        ));
        body.add(&footer);
        let tiles = Rc::new(tiles);
        if keys.contains(&"clock") {
            self.tick(time, tiles.clone());
        }
        self.set_live(&tiles, expanded);
        let weak = Rc::downgrade(self);
        self.hover
            .fullscreen_guard
            .set(c.0["fullscreen_guard"] == true);
        let peek = c.0["mascot_peek"] == true;
        self.hover.bind(expanded, move |open, inside| {
            if let Some(app) = weak.upgrade() {
                if app.docked.get() && !open {
                    app.window.hide();
                }
                app.planner.alerts.compact.set(!open);
                let show = (peek || inside) && tiles.mascot.is_some();
                if let Some(m) = &tiles.mascot {
                    m.set_compact(!open);
                }
                buddy.set_reveal_child(show);
                side.set_reveal_child(show);
                if app.expanded.replace(open) != open {
                    reveal(open);
                    app.set_live(&tiles, open);
                }
            }
        });
        for button in [&toggle, &arrow] {
            self.bind_drag(button);
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(a) = weak.upgrade() {
                    a.toggle_click();
                }
            });
        }
        window.resize(1, 1);
        root.show_all();
        if !self.docked.get() || expanded {
            window.show();
        }
        let (_, size) = root.preferred_size();
        self.place(size.width, size.height);
    }
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    let action = command.as_ref().and_then(|s| s.to_str()).unwrap_or("");
    if let Some(name) = action
        .strip_prefix("--")
        .filter(|name| platform::ACTIONS.contains(name))
    {
        if let Err(e) = platform::remote(name) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let dir = config::directory();
    if let Err(e) = fs::create_dir_all(&dir) {
        eprintln!("{e}");
        return;
    }
    let Ok(lock) = fs::File::open(&dir) else {
        eprintln!("Direktori Lunette tidak tersedia");
        return;
    };
    if let Err(e) = lock.try_lock() {
        eprintln!("Lunette sudah aktif atau direktori terkunci: {e}");
        std::process::exit(1);
    }
    if command.is_some() {
        if let Err(e) = platform::local(&dir, action, args.next().as_deref()) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let settings = Config::load(&fs::read_to_string(dir.join("config.json")).unwrap_or_default());
    let custom = fs::read(dir.join("custom.css")).ok();
    let app = start(settings, custom);
    app.connect_panel();
    gtk::main();
    app.hover.cancel();
    if let Some(id) = app.clock.take() {
        id.remove();
    }
    for id in app.timers.borrow_mut().drain(..) {
        id.remove();
    }
    if let Some(m) = app.music.borrow().upgrade() {
        m.disconnected();
    }
    app.hover.clear();
    app.planner.alerts.stop();
    let mut planner_ok = app.planner.flush();
    let mut settings_ok = app.writer.drain();
    while !planner_ok || !settings_ok {
        use i18n::tr;
        let files = match (planner_ok, settings_ok) {
            (true, _) => "config.json",
            (_, true) => "planner.json",
            _ => "config.json, planner.json",
        };
        let dialog = gtk::MessageDialog::new(
            None::<&gtk::Window>,
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Error,
            gtk::ButtonsType::None,
            tr("Gagal menyimpan"),
        );
        dialog.set_secondary_text(Some(&format!(
            "{files}\n{}",
            tr("Periksa ruang disk dan izin tulis sebelum mencoba lagi.")
        )));
        dialog.add_button(tr("Keluar tanpa menyimpan"), gtk::ResponseType::Reject);
        dialog.add_button(tr("Coba lagi"), gtk::ResponseType::Accept);
        dialog.set_default_response(gtk::ResponseType::Accept);
        let response = dialog.run();
        dialog.close();
        if response == gtk::ResponseType::Reject {
            std::process::exit(1);
        }
        planner_ok = app.planner.retry_failed();
        settings_ok = app.writer.retry_failed();
    }
}

fn start(settings: Config, custom: Option<Vec<u8>>) -> Rc<App> {
    if gtk::init().is_err() {
        eprintln!("Display GTK tidak tersedia. Jalankan dari sesi desktop X11.");
        std::process::exit(1);
    }
    i18n::set(settings.s("language"));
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
        writer: Rc::new(config::writer(dir.clone(), settings.clone())),
        #[cfg(test)]
        dir: dir.clone(),
        drag: Default::default(),
        docked: Cell::default(),
        grip: RefCell::default(),
        island: Default::default(),
        meter: RefCell::default(),
        panel_visible: Cell::default(),
        bands: gtk::gio::SimpleAction::new_stateful("bands", None, &Vec::<u8>::new().to_variant()),
        anchor: Cell::default(),
        play: Default::default(),
        music: Default::default(),
        track: gtk::gio::SimpleAction::new_stateful("track", None, &"".to_variant()),
        lease: RefCell::default(),
        hover: Rc::default(),
        planner: planner::Planner::new(dir),
        window,
        settings: RefCell::new(settings),
        expanded: Cell::new(false),
        provider,
        theme_timer: Cell::default(),
        clock: RefCell::default(),
        timers: RefCell::default(),
    });
    let weak = Rc::downgrade(&app);
    let last = RefCell::new(String::new());
    app.track.connect_state_notify(move |action| {
        let title = action
            .state()
            .and_then(|v| v.get::<String>())
            .unwrap_or_default();
        if !title.is_empty() && last.replace(title.clone()) != title {
            if let Some(a) = weak.upgrade() {
                a.planner.alerts.show("event_track", &title);
            }
        }
    });
    if let Some(settings) = gtk::Settings::default() {
        for prop in ["gtk-theme-name", "gtk-application-prefer-dark-theme"] {
            let weak = Rc::downgrade(&app);
            settings.connect_notify_local(Some(prop), move |_, _| {
                if let Some(a) = weak.upgrade() {
                    if a.settings.borrow().s("theme_mode") == "Sistem" {
                        a.restyle();
                    }
                }
            });
        }
    }
    app.hover.watch(&app.window);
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
