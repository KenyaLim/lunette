mod art;
mod calendar;
mod config;
mod focus;
mod hover;
mod icons;
mod mascot;
mod media;
mod metrics;
mod panel;
mod placement;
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
    drag: placement::Drag,
    dir: std::path::PathBuf,
    docked: Cell<bool>,
    grip: RefCell<Option<gtk::EventBox>>,
    bands: gtk::gio::SimpleAction,
    panel_visible: Cell<bool>,
    meter: RefCell<Option<std::rc::Weak<spectrum::Meter>>>,
    anchor: Cell<Option<(i32, i32)>>,
    track: gtk::gio::SimpleAction,
    lease: RefCell<Option<gtk::gio::SimpleAction>>,
    hover: Rc<hover::Hover>,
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
        if self.drag.active() {
            return;
        }
        if let Some((px, py)) = self.anchor.get() {
            if let Some(m) = display.monitor_at_point(px, py) {
                let r = m.workarea();
                let x = px
                    .saturating_sub(width / 2)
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
        window.set_opacity(c.opacities().1);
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
            if c.s("mascot_side") == "Bawah" {
                buddy.set_halign(gtk::Align::Center);
                root.add(&buddy);
            } else {
                let left = c.s("mascot_side") == "Kiri";
                side.set_transition_type(if left {
                    gtk::RevealerTransitionType::SlideLeft
                } else {
                    gtk::RevealerTransitionType::SlideRight
                });
                side.add(&buddy);
                bar.add(&side);
                if left {
                    bar.reorder_child(&side, 0);
                }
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
            m.panel.replace(Some(self.track.clone()));
        }
        let compact = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let details = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        details.add(&time);
        time.set_visible(keys.contains(&"clock"));
        // Keep the arrow after all content, including a right-side mascot.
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
                ("pan-up-symbolic", "Tutup panel")
            } else {
                ("pan-down-symbolic", "Buka panel")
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
        self.hover.bind(expanded, move |open, inside| {
            if let Some(app) = weak.upgrade() {
                if app.docked.get() && !open {
                    app.window.hide();
                }
                let show = inside && tiles.mascot.is_some();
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
    let dir = config::directory();
    let settings = Config::load(&fs::read_to_string(dir.join("config.json")).unwrap_or_default());
    let custom = fs::read(dir.join("custom.css")).ok();
    let app = start(settings, custom);
    app.connect_panel();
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
        dir: dir.clone(),
        drag: Default::default(),
        docked: Cell::default(),
        grip: RefCell::default(),
        meter: RefCell::default(),
        panel_visible: Cell::default(),
        bands: gtk::gio::SimpleAction::new_stateful("bands", None, &Vec::<u8>::new().to_variant()),
        anchor: Cell::default(),
        track: gtk::gio::SimpleAction::new_stateful("track", None, &"".to_variant()),
        lease: RefCell::default(),
        hover: Rc::default(),
        planner: planner::Planner::new(dir),
        window,
        settings: RefCell::new(settings),
        expanded: Cell::new(false),
        provider,
        clock: RefCell::default(),
        timers: RefCell::default(),
    });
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
