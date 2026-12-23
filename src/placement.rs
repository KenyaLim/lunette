//! Floating header drag in X11 root coordinates. Only persist a completed move.
use super::*;
use gtk::gio;

#[derive(Default)]
pub struct Drag {
    start: Cell<Option<(f64, f64, i32, i32)>>,
    moving: Cell<bool>,
    saving: Cell<bool>,
    pending: RefCell<Option<Config>>,
}
impl Drag {
    pub fn active(&self) -> bool {
        self.start.get().is_some()
    }
}
impl App {
    pub fn drag_handle(self: &Rc<Self>) -> gtk::EventBox {
        let grip = gtk::EventBox::new();
        grip.set_widget_name("drag-handle");
        grip.set_no_show_all(true);
        grip.set_visible(!self.docked.get());
        grip.set_tooltip_text(Some("Seret untuk memindahkan Lunette"));
        grip.set_size_request(28, 24);
        let dots = gtk::DrawingArea::new();
        dots.set_widget_name("drag-dots");
        // Do not let the expanding header slide out from underneath a grab.
        grip.add_events(gdk::EventMask::ENTER_NOTIFY_MASK | gdk::EventMask::LEAVE_NOTIFY_MASK);
        let weak = Rc::downgrade(self);
        grip.connect_enter_notify_event(move |_, _| {
            if let Some(a) = weak.upgrade() {
                a.hover.cancel();
            }
            glib::Propagation::Proceed
        });
        let weak = Rc::downgrade(self);
        grip.connect_leave_notify_event(move |_, _| {
            if let Some(a) = weak.upgrade() {
                if !a.expanded.get() && !a.drag.active() {
                    a.hover.resume();
                }
            }
            glib::Propagation::Proceed
        });
        dots.connect_draw(|area, cr| {
            let color = area.style_context().color(area.state_flags());
            cr.set_source_rgba(color.red(), color.green(), color.blue(), 1.);
            for x in [12., 18.] {
                for y in [-6., 0., 6.] {
                    cr.arc(
                        x,
                        area.allocated_height() as f64 / 2. + y,
                        1.85,
                        0.,
                        std::f64::consts::TAU,
                    );
                    let _ = cr.fill();
                }
            }
            glib::Propagation::Proceed
        });
        grip.add(&dots);
        dots.show();
        grip.connect_realize(|g| {
            if let Some(w) = g.window() {
                w.set_cursor(gdk::Cursor::from_name(&g.display(), "grab").as_ref());
            }
        });
        self.bind_drag(&grip);
        grip
    }
    pub fn bind_drag(self: &Rc<Self>, button: &impl IsA<gtk::Widget>) {
        button.add_events(
            gdk::EventMask::POINTER_MOTION_MASK
                | gdk::EventMask::BUTTON_PRESS_MASK
                | gdk::EventMask::BUTTON_RELEASE_MASK,
        );
        let weak = Rc::downgrade(self);
        button.connect_button_press_event(move |_, event| {
            if let Some(a) = weak.upgrade() {
                if !a.docked.get() && event.button() == 1 {
                    let (x, y) = event.root();
                    let (wx, wy) = a.window.position();
                    a.drag.start.set(Some((x, y, wx, wy)));
                    a.hover.cancel();
                }
            }
            glib::Propagation::Proceed
        });
        let weak = Rc::downgrade(self);
        button.connect_motion_notify_event(move |_, event| {
            if let Some(a) = weak.upgrade() {
                if let Some((x, y, wx, wy)) = a.drag.start.get() {
                    let (px, py) = event.root();
                    let (dx, dy) = ((px - x).round() as i32, (py - y).round() as i32);
                    if a.drag.moving.get() || dx.abs().max(dy.abs()) >= 6 {
                        a.drag.moving.set(true);
                        a.window.move_(wx + dx, wy + dy);
                    }
                }
            }
            glib::Propagation::Proceed
        });
        let weak = Rc::downgrade(self);
        button.connect_event_after(move |_, event| {
            if event.event_type() != gdk::EventType::ButtonRelease {
                return;
            }
            if let Some(a) = weak.upgrade() {
                if let Some((x, y, wx, wy)) = a.drag.start.take() {
                    if a.drag.moving.replace(false) {
                        let (px, py) = event.root_coords().unwrap_or((x, y));
                        a.drop_at(
                            px as i32,
                            py as i32,
                            wx + (px - x).round() as i32,
                            wy + (py - y).round() as i32,
                        );
                    }
                }
            }
        });
    }
    pub fn toggle_click(&self) {
        if !self.drag.moving.get() {
            self.hover.click(!self.expanded.get());
        }
    }
    pub fn drop_at(self: &Rc<Self>, px: i32, py: i32, x: i32, y: i32) {
        let display = self.window.display();
        if let Some(m) = display.monitor_at_point(px, py) {
            let index = (0..display.n_monitors())
                .find(|&i| display.monitor(i).as_ref() == Some(&m))
                .unwrap_or(-1);
            let r = m.workarea();
            let (w, h) = self.window.size();
            let left = (x - r.x()).clamp(0, (r.width() - w).max(0));
            let top = (y - r.y()).clamp(0, (r.height() - h).max(0));
            self.update_position(index, left - (r.width() - w).max(0) / 2, top);
        }
    }
    pub fn update_position(self: &Rc<Self>, monitor: i32, x: i32, y: i32) {
        let mut c = self.settings.borrow().clone();
        c.set_position(monitor, x, y);
        self.settings.replace(c.clone());
        let (w, h) = self.window.size();
        self.place(w, h);
        self.drag.pending.replace(Some(c));
        if self.drag.saving.replace(true) {
            return;
        }
        let a = self.clone();
        glib::MainContext::default().spawn_local(async move {
            loop {
                let Some(next) = a.drag.pending.take() else {
                    break;
                };
                let dir = a.dir.clone();
                if !matches!(
                    gio::spawn_blocking(move || next.save(dir)).await,
                    Ok(Ok(()))
                ) {
                    eprintln!("Gagal menyimpan posisi Lunette");
                }
            }
            a.drag.saving.set(false);
        });
    }
}
