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
            let Some(app) = weak.upgrade() else {
                return;
            };
            let group = gio::SimpleActionGroup::new();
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
            gio::bus_own_name_on_connection(
                &bus,
                "io.github.lunette.Desktop",
                gio::BusNameOwnerFlags::DO_NOT_QUEUE,
                |_, _| {},
                |_, _| gtk::main_quit(),
            );
            let lease = gio::SimpleAction::new("lease", Some(&bool::static_variant_type()));
            lease.connect_activate(move |_, arg| {
                if let Some(a) = weak.upgrade() {
                    a.dock(arg.and_then(|v| v.get()).unwrap_or(false));
                }
            });
            let on: glib::SendWeakRef<_> = lease.downgrade().into();
            let off = on.clone();
            app.lease.replace(Some(lease));
            gio::bus_watch_name_on_connection(
                &bus,
                "io.github.lunette.Cinnamon",
                gio::BusNameWatcherFlags::NONE,
                move |_, _, _| {
                    if let Some(a) = on.upgrade() {
                        a.activate(Some(&true.to_variant()));
                    }
                },
                move |_, _| {
                    if let Some(a) = off.upgrade() {
                        a.activate(Some(&false.to_variant()));
                    }
                },
            );
        });
    }
}
