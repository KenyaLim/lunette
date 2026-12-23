use crate::{calendar::Agenda, media::Music, metrics};
use gtk::{gio, glib, prelude::*};
use std::{cell::Cell, rc::Rc};

pub fn button(name: &str, hint: &str, click: impl Fn() + 'static) -> gtk::Button {
    let b = gtk::Button::from_icon_name(Some(name), gtk::IconSize::Button);
    b.set_tooltip_text(Some(hint));
    if let Some(a) = b.accessible() {
        a.set_name(hint);
    }
    b.connect_clicked(move |_| click());
    b
}

#[derive(Default)]
pub struct Tiles {
    date: Option<gtk::Label>,
    pub music: Option<Rc<Music>>,
    pub agenda: Option<Rc<Agenda>>,
    stats: Option<[gtk::Label; 3]>,
    pub mascot: Option<Rc<crate::mascot::Mascot>>,
    busy: Cell<bool>,
    previous: Cell<Option<(u64, u64)>>,
}
impl Tiles {
    pub fn add(&mut self, key: &str, panel: &gtk::Box, c: &crate::config::Config) {
        let tile: gtk::Widget = match key {
            "clock" => {
                let date = gtk::Label::new(None);
                self.date = Some(date.clone());
                date.upcast()
            }
            "system" => {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                row.set_halign(gtk::Align::Center);
                let stats = ["CPU  —", "RAM  —", "Baterai  —"].map(|v| gtk::Label::new(Some(v)));
                row.add(&stats[0]);
                row.add(&stats[1]);
                let badge = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                badge.set_widget_name("battery");
                badge.add(&stats[2]);
                row.add(&badge);
                self.stats = Some(stats);
                row.upcast()
            }
            "media" => {
                let m = Music::new(c, self.mascot.as_ref().map(Rc::downgrade));
                let card = m.card.clone();
                self.music = Some(m);
                card.upcast()
            }
            "calendar" => {
                let a = Agenda::new();
                let card = a.card.clone();
                self.agenda = Some(a);
                card.upcast()
            }
            _ => return,
        };
        tile.set_widget_name(key);
        tile.set_margin_start(12);
        tile.set_margin_end(12);
        panel.add(&tile);
    }
    pub fn date(&self, time: &glib::DateTime) {
        if let Some(date) = &self.date {
            if let Ok(text) = time.format("%A, %d %B %Y") {
                date.set_text(&text);
            }
        }
    }
    pub fn live(&self) -> bool {
        self.stats.is_some()
    }
    pub fn refresh(self: &Rc<Self>) {
        if self.busy.replace(true) {
            return;
        }
        let mut previous = self.previous.get();
        let weak = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let result = gio::spawn_blocking(move || {
                let stats = metrics::read(&mut previous);
                (previous, stats)
            })
            .await;
            if let Some(tiles) = weak.upgrade() {
                tiles.busy.set(false);
                if let (Ok((cpu, stats)), Some(label)) = (result, &tiles.stats) {
                    tiles.previous.set(cpu);
                    label[0].set_text(&stats.0);
                    label[1].set_text(&stats.1);
                    label[2].set_text(&stats.2);
                }
            }
        });
    }
}
