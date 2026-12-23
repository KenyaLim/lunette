//! Debounce boundary crossings without tracking the pointer outside Lunette.
use gtk::{gdk, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

type Update = Rc<dyn Fn(bool, bool)>;

#[derive(Default)]
pub struct Hover {
    pub fullscreen_guard: Cell<bool>,
    generation: Cell<u64>,
    inside: Cell<bool>,
    pending: Cell<Option<glib::SourceId>>,
    update: RefCell<Option<Update>>,
}

impl Hover {
    pub fn watch(self: &Rc<Self>, window: &gtk::Window) {
        window.add_events(gdk::EventMask::ENTER_NOTIFY_MASK | gdk::EventMask::LEAVE_NOTIFY_MASK);
        for enter in [true, false] {
            let weak = Rc::downgrade(self);
            let crossing = move |w: &gtk::Window, e: &gdk::EventCrossing| {
                // Ignore transitions between the header, child buttons and Mimi.
                if e.mode() == gdk::CrossingMode::Normal
                    && e.detail() != gdk::NotifyType::Inferior
                    && e.window() == w.window()
                    && !w.window().is_some_and(|win| win.is_pass_through())
                {
                    if let Some(h) = weak.upgrade() {
                        h.cross(enter);
                    }
                }
                glib::Propagation::Proceed
            };
            if enter {
                window.connect_enter_notify_event(crossing);
            } else {
                window.connect_leave_notify_event(crossing);
            }
        }
    }
    pub fn bind(&self, open: bool, update: impl Fn(bool, bool) + 'static) {
        update(open, self.inside.get());
        self.update.replace(Some(Rc::new(update)));
    }
    pub fn clear(&self) {
        self.update.take();
    }
    pub fn cancel(&self) {
        self.generation.set(self.generation.get() + 1);
        if let Some(timer) = self.pending.take() {
            timer.remove();
        }
    }
    pub fn click(&self, open: bool) {
        self.cancel();
        if let Some(update) = self.update.borrow().clone() {
            update(open, self.inside.get());
        }
    }
    pub fn resume(self: &Rc<Self>) {
        if self.inside.replace(false) {
            self.cross(true);
        }
    }
    pub fn cross(self: &Rc<Self>, enter: bool) {
        if self.inside.replace(enter) == enter {
            return;
        }
        self.cancel();
        let weak = Rc::downgrade(self);
        self.pending.set(Some(glib::timeout_add_local_once(
            Duration::from_millis(if enter { 90 } else { 220 }),
            move || {
                if let Some(h) = weak.upgrade() {
                    h.pending.take();
                    if enter && h.fullscreen_guard.get() {
                        let gen = h.generation.get();
                        glib::MainContext::default().spawn_local(async move {
                            let blocked = gtk::gio::spawn_blocking(crate::platform::fullscreen)
                                .await
                                .unwrap_or(false);
                            if !blocked && gen == h.generation.get() && h.inside.get() {
                                h.click(true);
                            }
                        });
                        return;
                    }
                    if let Some(update) = h.update.borrow().clone() {
                        update(enter, enter);
                    }
                }
            },
        )));
    }
}
