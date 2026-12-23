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
    fn finish(&mut self, now: i64) -> bool {
        if self.start.is_none() || self.limit == 0 || self.remaining(now) > 0 {
            return false;
        }
        self.pause(now);
        true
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
    glib::monotonic_time()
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
    owner: RefCell<std::rc::Weak<crate::planner::Planner>>,
    stats: gtk::Label,
    durations: Cell<[i32; 5]>,
    auto: Cell<bool>,
    restore: Cell<bool>,
    cycle: Cell<u32>,
}
impl Focus {
    pub fn new(announce: impl Fn(&str) + 'static) -> Rc<Self> {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let mode = gtk::ComboBoxText::new();
        for title in [
            "Pomodoro",
            crate::i18n::tr("Istirahat"),
            "Timer",
            "Stopwatch",
            crate::i18n::tr("Jeda panjang"),
        ] {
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
        let start = gtk::Button::with_label(crate::i18n::tr("Mulai"));
        start.set_widget_name("focus-start");
        let reset = gtk::Button::with_label(crate::i18n::tr("Atur ulang"));
        controls.add(&start);
        controls.add(&reset);
        page.add(&controls);
        let stats = gtk::Label::new(None);
        stats.set_widget_name("caption");
        page.add(&stats);
        let badge = gtk::Label::new(None);
        badge.set_no_show_all(true);
        let f = Rc::new(Self {
            stats,
            owner: Default::default(),
            durations: Cell::new([25, 5, 10, 0, 15]),
            auto: Cell::default(),
            restore: Cell::default(),
            cycle: Cell::default(),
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
                f.minutes
                    .set_value(f.durations.get()[index as usize].max(1) as f64);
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
    pub fn configure(&self, p: &Rc<crate::planner::Planner>, c: &crate::config::Config) {
        let first = self.owner.borrow().upgrade().is_none();

        self.auto.set(c.0["auto_focus"] == true);
        self.restore.set(c.0["resume_focus"] == true);
        let durations = [
            c.n("work_minutes"),
            c.n("short_minutes"),
            10,
            0,
            c.n("long_minutes"),
        ];
        let old = self.durations.replace(durations);
        if self.run.borrow().start.is_none()
            && self.run.borrow().elapsed == 0
            && (first || old != durations)
        {
            self.minutes
                .set_value(durations[self.mode.active().unwrap_or(0) as usize].max(1) as f64);
        }
        if first && self.restore.get() {
            if let Some((mode, minutes, elapsed)) = p.session() {
                self.mode.set_active(Some(mode));
                self.minutes.set_value(minutes as f64);
                self.reset();
                self.run.borrow_mut().elapsed = elapsed;
                self.start.set_label(crate::i18n::tr("Lanjut"));
                self.paint();
            }
        }
        self.owner.replace(Rc::downgrade(p));
        self.checkpoint(true);
        self.history(&p.history());
    }
    pub fn stop(&self) {
        if let Some(id) = self.source.take() {
            id.remove();
            self.run.borrow_mut().pause(now());
        }
    }
    fn checkpoint(&self, force: bool) {
        if !force && !self.restore.get() {
            return;
        }
        if let Some(p) = self.owner.borrow().upgrade() {
            let session = self.snapshot();
            if force || checkpoint_due(p.session(), session) {
                p.checkpoint(session);
            }
        }
    }
    pub fn snapshot(&self) -> Option<(u32, i32, i64)> {
        let elapsed = self.run.borrow().elapsed(now());
        (self.restore.get() && elapsed > 0).then(|| {
            (
                self.mode.active().unwrap_or(0),
                self.minutes.value_as_int(),
                elapsed,
            )
        })
    }
    fn history(&self, entries: &[(i64, u32)]) {
        let Ok(today) = glib::DateTime::now_local().and_then(|d| d.format("%F")) else {
            return;
        };
        let mut daily = 0u64;
        let mut recent = vec![];
        for &(stamp, min) in entries.iter().rev() {
            if let Ok(d) = glib::DateTime::from_unix_local(stamp) {
                if d.format("%F").ok().as_ref() == Some(&today) {
                    daily += min as u64;
                }
                if recent.len() < 20 {
                    if let Ok(date) = d.format("%d/%m %H:%M") {
                        recent.push(format!("{date} · {min} m"));
                    }
                }
            }
        }
        self.stats
            .set_text(&format!("Fokus hari ini · {daily} menit"));
        self.stats.set_tooltip_text(Some(&recent.join("\n")));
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
                self.minutes.value_as_int() as i64 * 60_000_000
            },
            ..Run::default()
        });
        self.start.set_label(crate::i18n::tr("Mulai"));
        self.badge.hide();
        self.paint();
        self.checkpoint(true);
    }
    fn paint(&self) {
        let run = self.run.borrow();
        let left = run.remaining(now());
        let seconds = if run.limit == 0 {
            left / 1_000_000
        } else {
            (left + 999_999) / 1_000_000
        };
        let text = format!("{:02}:{:02}", seconds / 60, seconds % 60);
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
            self.start.set_label(crate::i18n::tr("Lanjut"));
            self.badge.hide();
            self.paint();
            self.checkpoint(true);
            return;
        }
        self.run.borrow_mut().start = Some(now());
        self.mode.set_sensitive(false);
        self.minutes.set_sensitive(false);
        self.start.set_label(crate::i18n::tr("Jeda"));
        self.badge.show();
        self.checkpoint(true);
        self.paint();
        let weak = Rc::downgrade(self);
        self.source.set(Some(glib::timeout_add_local(
            Duration::from_secs(1),
            move || {
                let Some(f) = weak.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                f.paint();
                let finished = f.run.borrow_mut().finish(now());
                if finished {
                    f.source.take();
                    let mode = f.mode.active().unwrap_or(0);
                    let minutes = f.minutes.value_as_int();
                    (f.announce)(&format!(
                        "{} selesai",
                        f.mode.active_text().unwrap_or_default()
                    ));
                    f.reset();
                    if mode == 0 {
                        f.cycle.set((f.cycle.get() + 1) % 4);
                        if let Some(p) = f.owner.borrow().upgrade() {
                            p.completed(minutes as u32);
                            f.history(&p.history());
                        }
                    }
                    if f.auto.get() && matches!(mode, 0 | 1 | 4) {
                        f.mode.set_active(Some(if mode != 0 {
                            0
                        } else if f.cycle.get() == 0 {
                            4
                        } else {
                            1
                        }));
                        f.toggle();
                    }
                    return glib::ControlFlow::Break;
                }
                f.checkpoint(false);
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

#[test]
fn once_at_deadline() {
    let mut r = Run {
        limit: 1_000_000,
        start: Some(50),
        elapsed: 0,
    };
    assert!(!r.finish(999_999));
    assert!(r.finish(1_000_050));
    assert!(!r.finish(9_000_000));
}

fn checkpoint_due(previous: Option<(u32, i32, i64)>, current: Option<(u32, i32, i64)>) -> bool {
    match (previous, current) {
        (Some((m, d, t)), Some((mode, duration, elapsed))) if (m, d) == (mode, duration) => {
            elapsed < t || elapsed - t >= 60_000_000
        }
        _ => previous != current,
    }
}
#[test]
fn throttled_session_recovery() {
    let session = |us| Some((0, 25, us));
    assert!(checkpoint_due(None, session(10)));
    assert!(!checkpoint_due(session(10), session(60_000_009)));
    assert!(checkpoint_due(session(10), session(60_000_010)));
    assert!(checkpoint_due(session(10), None));
}
