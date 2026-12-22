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
    stats: Option<gtk::Label>,
    busy: Cell<bool>,
    previous: Cell<Option<(u64, u64)>>,
}
impl Tiles {
    pub fn add(&mut self, key: &str, panel: &gtk::Box, chars: i32, ms: u32) {
        let tile: gtk::Widget = match key {
            "clock" => {
                let date = gtk::Label::new(None);
                self.date = Some(date.clone());
                date.upcast()
            }
            "system" => {
                let stats = gtk::Label::new(Some("CPU —    RAM —    Baterai —"));
                stats.set_line_wrap(true);
                self.stats = Some(stats.clone());
                stats.upcast()
            }
            "media" => {
                let m = Music::new(chars, ms);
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
                    label.set_text(&stats);
                }
            }
        });
    }
}
