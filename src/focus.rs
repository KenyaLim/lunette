use gtk::{glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

#[derive(Default)]
struct Run {
    start: Option<i64>,
    elapsed: i64,
    limit: i64,
}
impl Run {
    fn elapsed(&self, now: i64) -> i64 {
        self.elapsed + self.start.map(|s| (now - s).max(0)).unwrap_or(0)
    }
    fn pause(&mut self, now: i64) {
        self.elapsed = self.elapsed(now);
        self.start = None;
    }
    fn remaining(&self, now: i64) -> i64 {
        if self.limit == 0 {
            self.elapsed(now)
        } else {
            (self.limit - self.elapsed(now)).max(0)
        }
    }
}
fn now() -> i64 {
    glib::real_time() / 1_000_000
}
pub struct Focus {
    pub page: gtk::Box,
    pub badge: gtk::Label,
    display: gtk::Label,
    progress: gtk::ProgressBar,
    mode: gtk::ComboBoxText,
    minutes: gtk::SpinButton,
    start: gtk::Button,
    run: RefCell<Run>,
    source: Cell<Option<glib::SourceId>>,
    announce: Box<dyn Fn(&str)>,
}
impl Focus {
    pub fn new(announce: impl Fn(&str) + 'static) -> Rc<Self> {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let mode = gtk::ComboBoxText::new();
        for title in ["Pomodoro", "Istirahat", "Timer", "Stopwatch"] {
            mode.append_text(title);
        }
        mode.set_active(Some(0));
        let minutes = gtk::SpinButton::with_range(1., 720., 1.);
        minutes.set_value(25.);
        minutes.set_tooltip_text(Some("Durasi dalam menit"));
        line.pack_start(&mode, true, true, 0);
        line.add(&minutes);
        page.add(&line);
        let display = gtk::Label::new(None);
        display.set_widget_name("countdown");
        page.add(&display);
        let progress = gtk::ProgressBar::new();
        page.add(&progress);
        let controls = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        controls.set_halign(gtk::Align::Center);
        let start = gtk::Button::with_label("Mulai");
        start.set_widget_name("focus-start");
        let reset = gtk::Button::with_label("Atur ulang");
        controls.add(&start);
        controls.add(&reset);
        page.add(&controls);
        let badge = gtk::Label::new(None);
        badge.set_no_show_all(true);
        let f = Rc::new(Self {
            page,
            badge,
            display,
            progress,
            mode,
            minutes,
            start,
            run: RefCell::default(),
            source: Cell::new(None),
            announce: Box::new(announce),
        });
        let weak = Rc::downgrade(&f);
        f.mode.connect_changed(move |m| {
            if let Some(f) = weak.upgrade() {
                let index = m.active().unwrap_or(0);
                f.minutes.set_value(match index {
                    0 => 25.,
                    1 => 5.,
                    _ => 10.,
                });
                f.reset();
            }
        });
        let weak = Rc::downgrade(&f);
        f.minutes.connect_value_changed(move |_| {
            if let Some(f) = weak.upgrade() {
                f.reset();
            }
        });
        let weak = Rc::downgrade(&f);
        reset.connect_clicked(move |_| {
            if let Some(f) = weak.upgrade() {
                f.reset();
            }
        });
        let weak = Rc::downgrade(&f);
        f.start.connect_clicked(move |_| {
            if let Some(f) = weak.upgrade() {
                f.toggle();
            }
        });
        f.reset();
        f
    }
    fn reset(&self) {
        if let Some(id) = self.source.take() {
            id.remove();
        }
        let stopwatch = self.mode.active() == Some(3);
        self.minutes.set_sensitive(!stopwatch);
        self.mode.set_sensitive(true);
        self.run.replace(Run {
            limit: if stopwatch {
                0
            } else {
                self.minutes.value_as_int() as i64 * 60
            },
            ..Run::default()
        });
        self.start.set_label("Mulai");
        self.badge.hide();
        self.paint();
    }
    fn paint(&self) {
        let run = self.run.borrow();
        let left = run.remaining(now());
        let text = format!("{:02}:{:02}", left / 60, left % 60);
        self.display.set_text(&text);
        self.badge.set_text(&format!("◷  {text}"));
        self.progress.set_fraction(if run.limit > 0 {
            1. - left as f64 / run.limit as f64
        } else {
            0.
        });
    }
    fn toggle(self: &Rc<Self>) {
        if let Some(id) = self.source.take() {
            id.remove();
            self.run.borrow_mut().pause(now());
            self.start.set_label("Lanjut");
            self.badge.hide();
            self.paint();
            return;
        }
        self.run.borrow_mut().start = Some(now());
        self.mode.set_sensitive(false);
        self.minutes.set_sensitive(false);
        self.start.set_label("Jeda");
        self.badge.show();
        self.paint();
        let weak = Rc::downgrade(self);
        self.source.set(Some(glib::timeout_add_local(
            Duration::from_secs(1),
            move || {
                let Some(f) = weak.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                f.paint();
                let finished = {
                    let run = f.run.borrow();
                    run.limit > 0 && run.remaining(now()) == 0
                };
                if finished {
                    f.source.take();
                    (f.announce)(&format!("{} selesai", f.mode.active_text().unwrap()));
                    f.reset();
                    return glib::ControlFlow::Break;
                }
                glib::ControlFlow::Continue
            },
        )));
    }
}

#[test]
fn pause_and_resume() {
    let mut run = Run {
        limit: 60,
        start: Some(10),
        elapsed: 0,
    };
    run.pause(30);
    assert_eq!(run.remaining(200), 40);
    run.start = Some(200);
    assert_eq!(run.remaining(250), 0);
    run.limit = 0;
    assert_eq!(run.remaining(250), 70);
}
