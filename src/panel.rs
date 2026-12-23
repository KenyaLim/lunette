//! Session-local bridge. Cinnamon owns the panel lease, Rust owns the dashboard.
use super::*;
use gtk::gio;

impl App {
    pub fn sync_panel_meter(&self) {
        let visible = self.docked.get() && self.panel_visible.get();
        if let Some(m) = self.meter.borrow().as_ref().and_then(|w| w.upgrade()) {
            m.set_panel(visible.then(|| self.bands.clone()));
        }
        if !visible || self.meter.borrow().is_none() {
            self.bands.set_state(&Vec::<u8>::new().to_variant());
        }
    }
    pub fn dock(&self, attached: bool) {
        if self.docked.replace(attached) == attached {
            return;
        }
        if !attached {
            self.panel_visible.set(false);
        }
        self.sync_panel_meter();
        if let Some(grip) = self.grip.borrow().as_ref() {
            grip.set_visible(!attached);
        }
        self.hover.click(false);
        self.anchor.set(None);
        if attached {
            self.window.hide();
        } else {
            self.window.show();
            let (w, h) = self.window.size();
            self.place(w, h);
        }
    }
    pub fn panel_toggle(&self, x: i32, y: i32) {
        if !self.docked.get() {
            return;
        }
        if self.expanded.get() {
            self.hover.click(false);
            return;
        }
        self.anchor.set(Some((x, y)));
        self.window.show();
        self.hover.click(true);
        let (w, h) = self.window.size();
        self.place(w, h);
        self.window.present();
    }
    pub fn connect_panel(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else {
                return;
            };
            bus.set_exit_on_close(false);
            let Some(app) = weak.upgrade() else {
                return;
            };
            let group = gio::SimpleActionGroup::new();
            for name in platform::ACTIONS {
                let action = gio::SimpleAction::new(name, None);
                let w = weak.clone();
                action.connect_activate(move |_, _| {
                    if let Some(a) = w.upgrade() {
                        match name {
                            "preferences" => a.preferences(),
                            "play-pause" => {
                                if let Some(b) =
                                    a.play.borrow().upgrade().filter(|b| b.is_sensitive())
                                {
                                    b.emit_clicked();
                                }
                            }
                            _ => a.toggle_click(),
                        }
                    }
                });
                group.add_action(&action);
            }
            group.add_action(&app.track);
            group.add_action(&app.bands);
            let visible =
                gio::SimpleAction::new("meter-visible", Some(&bool::static_variant_type()));
            let w = weak.clone();
            visible.connect_activate(move |_, arg| {
                if let Some(a) = w.upgrade() {
                    a.panel_visible
                        .set(arg.and_then(|v| v.get()).unwrap_or(false));
                    a.sync_panel_meter();
                }
            });
            group.add_action(&visible);
            let show = gio::SimpleAction::new("toggle", Some(&<(i32, i32)>::static_variant_type()));
            let w = weak.clone();
            show.connect_activate(move |_, arg| {
                if let (Some(a), Some((x, y))) =
                    (w.upgrade(), arg.and_then(|v| v.get::<(i32, i32)>()))
                {
                    a.panel_toggle(x, y);
                }
            });
            group.add_action(&show);
            let reset = gio::SimpleAction::new("center", None);
            let w = weak.clone();
            reset.connect_activate(move |_, _| {
                if let Some(a) = w.upgrade() {
                    a.update_position(-1, 0, 8);
                }
            });
            group.add_action(&reset);
            if bus
                .export_action_group("/io/github/lunette/Panel", &group)
                .is_err()
            {
                return;
            }
            // gio 0.18's on-connection name callbacks unwrap a nullable connection
            // on bus loss. Use explicit daemon requests and owner signals instead.
            let lease = gio::SimpleAction::new("lease", Some(&bool::static_variant_type()));
            let w = weak.clone();
            lease.connect_activate(move |_, _| {
                if let Some(a) = w.upgrade() {
                    a.dock(false);
                    if let Some(m) = a.music.borrow().upgrade() {
                        m.disconnected();
                    }
                }
            });
            let off: glib::SendWeakRef<_> = lease.downgrade().into();
            bus.connect_closed(move |_, _, _| {
                let w = off.clone();
                glib::idle_add_once(move || {
                    if let Some(a) = w.upgrade() {
                        a.activate(Some(&false.to_variant()));
                    }
                });
            });
            app.lease.replace(Some(lease));
            drop(app);
            const CINNAMON: &str = "io.github.lunette.Cinnamon";
            const DBUS: &str = "org.freedesktop.DBus";
            let request = |name: &str, args: glib::Variant| {
                bus.call_future(
                    Some(DBUS),
                    "/org/freedesktop/DBus",
                    DBUS,
                    name,
                    Some(&args),
                    None,
                    gio::DBusCallFlags::NONE,
                    1500,
                )
            };
            let changed = Rc::new(Cell::new(false));
            let seen = changed.clone();
            let w = weak.clone();
            let watch = bus.signal_subscribe(
                Some(DBUS),
                Some(DBUS),
                Some("NameOwnerChanged"),
                Some("/org/freedesktop/DBus"),
                Some(CINNAMON),
                gio::DBusSignalFlags::NONE,
                move |_, _, _, _, _, args| {
                    if let Some((_, _, owner)) = args.get::<(String, String, String)>() {
                        seen.set(true);
                        if let Some(a) = w.upgrade() {
                            a.dock(!owner.is_empty());
                        }
                    }
                },
            );
            let result = request(
                "RequestName",
                ("io.github.lunette.Desktop", 4u32).to_variant(),
            )
            .await;
            if !matches!(result.ok().and_then(|v| v.get::<(u32,)>()), Some((1 | 4,))) {
                bus.signal_unsubscribe(watch);
                return;
            }
            let owned = request("NameHasOwner", (CINNAMON,).to_variant())
                .await
                .ok()
                .and_then(|v| v.get::<(bool,)>());
            if !changed.get() {
                if let (Some(a), Some((attached,))) = (weak.upgrade(), owned) {
                    a.dock(attached);
                }
            }
        });
    }
}
