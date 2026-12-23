//! A dedicated GTK button keeps the mascot outside the toggle's hit area.
mod motion;
mod rig;
use crate::{config::Config, metrics};
use gtk::{gdk, gio, glib, prelude::*};
use motion::{Inputs, State};
use rig::{Pose, Renderer};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

pub struct Mascot {
    pub button: gtk::Button,
    area: gtk::DrawingArea,
    edge: glib::WeakRef<gtk::Box>,
    config: Config,
    renderer: RefCell<Box<dyn Renderer>>,
    pose: Cell<Pose>,
    inputs: RefCell<Inputs>,
    started: Cell<Option<Instant>>,
    active: Cell<Instant>,
    last: Cell<Instant>,
    jump: Cell<Option<Instant>>,
    cheer: Cell<Option<Instant>>,
    frame: Cell<Option<glib::SourceId>>,
    power: Cell<Option<glib::SourceId>>,
}
fn cancel(cell: &Cell<Option<glib::SourceId>>) {
    if let Some(id) = cell.take() {
        id.remove();
    }
}
impl Drop for Mascot {
    fn drop(&mut self) {
        cancel(&self.frame);
        cancel(&self.power);
    }
}
impl Mascot {
    pub fn new(c: &Config, startup: bool) -> Option<Rc<Self>> {
        if c.0["mascot"] != true {
            return None;
        }
        let button = gtk::Button::new();
        button.set_widget_name("mascot");
        button.set_tooltip_text(Some("Mimi"));
        button.set_valign(gtk::Align::Center);
        if let Some(a) = button.accessible() {
            a.set_name("Maskot Lunette");
        }
        let area = gtk::DrawingArea::new();
        let size = c.n("mascot_size");
        area.set_size_request(size, size);
        button.add(&area);
        let now = Instant::now();
        let m = Rc::new(Self {
            cheer: Cell::default(),
            button,
            area,
            edge: Default::default(),
            config: c.clone(),
            renderer: RefCell::new(Box::new(rig::Bunny::new(size * 2)?)),
            pose: Cell::default(),
            inputs: RefCell::new(Inputs {
                startup: startup && c.duration(350) > 0,
                ..Inputs::default()
            }),
            started: Cell::default(),
            active: Cell::new(now),
            last: Cell::new(now),
            jump: Cell::default(),
            frame: Cell::default(),
            power: Cell::default(),
        });
        let w = Rc::downgrade(&m);
        m.area.connect_draw(move |_, ctx| {
            if let Some(m) = w.upgrade() {
                m.paint(ctx);
            }
            glib::Propagation::Proceed
        });
        m.button.add_events(
            gdk::EventMask::POINTER_MOTION_MASK
                | gdk::EventMask::ENTER_NOTIFY_MASK
                | gdk::EventMask::LEAVE_NOTIFY_MASK,
        );
        let w = Rc::downgrade(&m);
        m.button.connect_enter_notify_event(move |_, _| {
            if let Some(m) = w.upgrade() {
                m.inputs.borrow_mut().hover = true;
                m.activity();
            }
            glib::Propagation::Proceed
        });
        let w = Rc::downgrade(&m);
        m.button.connect_motion_notify_event(move |b, e| {
            if let Some(m) = w.upgrade() {
                m.inputs.borrow_mut().pointer =
                    (e.position().0 / b.allocated_width().max(1) as f64 * 2. - 1.).clamp(-1., 1.);
                if m.active.get().elapsed().as_secs_f64() >= m.config.n("sleep_seconds") as f64 {
                    m.activity();
                } else {
                    m.active.set(Instant::now());
                }
            }
            glib::Propagation::Proceed
        });
        let w = Rc::downgrade(&m);
        m.button.connect_leave_notify_event(move |_, _| {
            if let Some(m) = w.upgrade() {
                m.inputs.borrow_mut().hover = false;
                m.activity();
            }
            glib::Propagation::Proceed
        });
        let w = Rc::downgrade(&m);
        m.button.connect_clicked(move |_| {
            if let Some(m) = w.upgrade() {
                if m.config.duration(350) > 0 {
                    m.jump.set(Some(Instant::now()));
                }
                m.activity();
            }
        });
        let w = Rc::downgrade(&m);
        m.area.connect_map(move |_| {
            if let Some(m) = w.upgrade() {
                if m.started.get().is_none() {
                    m.started.set(Some(Instant::now()));
                }
                m.activity();
                m.read_power();
            }
        });
        let w = Rc::downgrade(&m);
        m.area.connect_unmap(move |_| {
            if let Some(m) = w.upgrade() {
                m.redraw_edge();
                cancel(&m.frame);
                cancel(&m.power);
                m.inputs.borrow_mut().rhythm = Default::default();
            }
        });
        if c.s("mascot_skin") == "Gambar lokal" {
            let path = c.s("mascot_path").to_owned();
            let w = Rc::downgrade(&m);
            glib::MainContext::default().spawn_local(async move {
                let data = gio::spawn_blocking(move || crate::art::local(&path))
                    .await
                    .ok()
                    .flatten();
                if let Some(m) = w.upgrade() {
                    if let Some(data) = data {
                        m.renderer.replace(Box::new(rig::Picture(data.image())));
                        m.area.queue_draw();
                    } else {
                        m.button
                            .set_tooltip_text(Some("Gambar tidak tersedia · memakai Mimi"));
                    }
                }
            });
        }
        Some(m)
    }
    fn paint(&self, ctx: &gtk::cairo::Context) {
        let s = self
            .area
            .allocated_width()
            .min(self.area.allocated_height()) as f64
            / 192.;
        let _ = ctx.save();
        ctx.scale(s, s);
        let pose = self.pose.get();
        if self.config.s("mascot_skin") == "Mimi" {
            rig::peek(ctx, self.config.s("mascot_side"));
        } else {
            rig::shadow(ctx, pose.rise);
        }
        self.renderer.borrow().paint(ctx, pose);
        if self.config.0["bow"] == true && self.config.s("mascot_skin") == "Mimi" {
            rig::bow(ctx, pose);
        }
        let _ = ctx.restore();
    }

    // GTK clips the drawing area at the button's straight left edge.
    // Continue the same pose behind the panel, only in its rounded corners.
    pub fn join_right_edge(self: &Rc<Self>, panel: &gtk::Box) {
        if self.config.s("mascot_skin") != "Mimi" || self.config.n("radius") == 0 {
            return;
        }
        self.edge.set(Some(panel));
        let weak = Rc::downgrade(self);
        panel.connect_draw(move |panel, ctx| {
            if let Some(m) = weak.upgrade().filter(|m| m.area.is_mapped()) {
                let w = panel.allocated_width();
                let h = panel.allocated_height();
                let radius = (m.config.n("radius") as f64).min(h.min(w) as f64 / 2.);
                if let Some((x, y)) = m.area.translate_coordinates(panel, 0, 0) {
                    // During a slide the button is partly concealed by its revealer.
                    if x == w
                        && ctx.clip_extents().is_ok_and(|(_, top, right, _)| {
                            right > w as f64 - radius
                                && top < (y + m.area.allocated_height()) as f64
                        })
                    {
                        let _ = ctx.save();
                        ctx.translate(w as f64, 0.);
                        rig::clip_corners(ctx, h as f64, radius);
                        ctx.translate(0., y as f64);
                        m.paint(ctx);
                        let _ = ctx.restore();
                    }
                }
            }
            glib::Propagation::Proceed
        });
    }

    fn redraw_edge(&self) {
        if let Some(panel) = self.edge.upgrade() {
            let r = self.config.n("radius").min(panel.allocated_width());
            panel.queue_draw_area(
                panel.allocated_width() - r,
                0,
                r,
                self.area.allocated_height(),
            );
        }
    }

    // Side positions match the compact header height. A hanging mascot has its own row.
    pub fn set_compact(&self, compact: bool) {
        if self.config.s("mascot_side") != "Bawah" {
            let size = self.config.n("mascot_size");
            let side = if compact {
                size.min(self.config.n("height"))
            } else {
                size
            };
            self.area.set_size_request(side, side);
        }
    }

    pub fn activity(self: &Rc<Self>) {
        self.active.set(Instant::now());
        self.animate();
    }
    pub fn celebrate(self: &Rc<Self>, key: &str) {
        if self.config.0[key] == true && self.area.is_mapped() && self.config.duration(350) > 0 {
            self.cheer.set(Some(Instant::now()));
            self.activity();
        }
    }
    pub fn bass(&self, level: f64) {
        if self.area.is_mapped() && self.config.0["dance"] == true {
            if let Some(start) = self.started.get() {
                self.inputs
                    .borrow_mut()
                    .rhythm
                    .sample(level, start.elapsed().as_secs_f64());
            }
        }
    }
    pub fn playing(self: &Rc<Self>, value: bool) {
        let changed = self.inputs.borrow().music != value;
        self.inputs.borrow_mut().music = value;
        if changed {
            self.inputs.borrow_mut().rhythm = Default::default();
            self.activity();
        }
    }
    fn read_power(self: &Rc<Self>) {
        if self.config.0["charge"] != true && self.config.0["low"] != true {
            return;
        }
        let w = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let state = gio::spawn_blocking(metrics::power)
                .await
                .unwrap_or_default();
            if let Some(m) = w.upgrade() {
                if !m.area.is_mapped() {
                    return;
                }
                {
                    let mut input = m.inputs.borrow_mut();
                    input.low = state.0.is_some_and(|n| n <= 20);
                    input.charging = state.1;
                }
                m.animate();
                cancel(&m.power);
                m.power
                    .set(Some(glib::timeout_add_seconds_local_once(30, move || {
                        if let Some(m) = w.upgrade() {
                            m.power.take();
                            m.read_power();
                        }
                    })));
            }
        });
    }
    fn animate(self: &Rc<Self>) {
        cancel(&self.frame);
        if !self.area.is_mapped() {
            return;
        }
        let speed = self.config.n("mascot_speed") as f64 / 100.;
        let moving = self.config.duration(350) > 0;
        let mut inputs = self.inputs.borrow_mut();
        inputs.inactive = self.active.get().elapsed().as_secs_f64();
        inputs.celebration = self.cheer.get().map(|t| t.elapsed().as_secs_f64() * speed);
        inputs.jump_age = self.jump.get().map(|t| t.elapsed().as_secs_f64() * speed);
        inputs.seconds = self
            .started
            .get()
            .unwrap_or_else(Instant::now)
            .elapsed()
            .as_secs_f64();
        let t = inputs.seconds * speed;
        let (goal, delay) = inputs.target(&self.config, t, moving);
        let state = inputs.state(&self.config, t);
        drop(inputs);
        let tempo = if delay == motion::DANCE_MS { 1. } else { speed };
        let dt = self
            .last
            .replace(Instant::now())
            .elapsed()
            .as_secs_f64()
            .min(0.15);
        let mut pose = self.pose.get();
        if moving {
            pose.approach(goal, 1. - (-dt * tempo * 20.).exp());
        } else {
            pose = goal;
        }
        self.pose.set(pose);
        self.redraw_edge();
        self.area.queue_draw();
        if !moving {
            return;
        }
        let settled = pose.near(goal);
        let breathing = self.config.0["breath"] == true
            && self.config.s("profile") != "Power Saver"
            && self.config.n("mascot_intensity") > 0;
        if settled && state == State::Asleep && !breathing {
            return;
        }
        let w = Rc::downgrade(self);
        let mut ms = (delay as f64 / tempo).clamp(20., 450.) as u64;
        if !settled
            && matches!(
                state,
                State::Asleep | State::Hover | State::Low | State::Charging | State::Idle
            )
            && (pose.ears - goal.ears).abs() > 0.05
        {
            ms = 30;
        }
        if settled
            && matches!(state, State::Low | State::Charging | State::Idle)
            && self.config.0["breath"] != true
            && self.config.0["blink"] != true
            && !self.inputs.borrow().music
        {
            if self.config.0["sleep"] != true {
                return;
            }
            ms = (self.config.n("sleep_seconds") as u64 * 1000)
                .saturating_sub(self.active.get().elapsed().as_millis() as u64)
                .max(1);
        }
        ms = match self.config.s("profile") {
            "Power Saver" => ms.max(85),
            "Smooth" if ms <= 50 => ms.min(20),
            _ => ms,
        };
        self.frame.set(Some(glib::timeout_add_local_once(
            Duration::from_millis(ms),
            move || {
                if let Some(m) = w.upgrade() {
                    m.frame.take();
                    m.animate();
                }
            },
        )));
    }
}
