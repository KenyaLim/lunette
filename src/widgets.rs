use crate::{media, metrics};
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
    track: Option<gtk::Label>,
    stats: Option<gtk::Label>,
    busy: Cell<bool>,
    previous: Cell<Option<(u64, u64)>>,
}
impl Tiles {
    pub fn add(&mut self, key: &str, panel: &gtk::Box) {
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
                let tile = gtk::Box::new(gtk::Orientation::Vertical, 4);
                let track = gtk::Label::new(Some("Media"));
                track.set_ellipsize(gtk::pango::EllipsizeMode::End);
                tile.add(&track);
                self.track = Some(track);
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                row.set_halign(gtk::Align::Center);
                let busy = Rc::new(Cell::new(false));
                let icons = [
                    ("media-skip-backward-symbolic", "Sebelumnya"),
                    ("media-playback-start-symbolic", "Putar / jeda"),
                    ("media-skip-forward-symbolic", "Berikutnya"),
                ];
                for (action, (icon, hint)) in media::ACTIONS.into_iter().zip(icons) {
                    let busy = busy.clone();
                    row.add(&button(icon, hint, move || {
                        if busy.replace(true) {
                            return;
                        }
                        let busy = busy.clone();
                        glib::MainContext::default().spawn_local(async move {
                            let _ = gio::spawn_blocking(move || media::run(&[action])).await;
                            busy.set(false);
                        });
                    }));
                }
                tile.add(&row);
                tile.upcast()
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
        self.stats.is_some() || self.track.is_some()
    }
    pub fn refresh(self: &Rc<Self>) {
        if self.busy.replace(true) {
            return;
        }
        let system = self.stats.is_some();
        let media = self.track.is_some();
        let mut previous = self.previous.get();
        let weak = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let result = gio::spawn_blocking(move || {
                let stats = system.then(|| metrics::read(&mut previous));
                let track = media.then(media::title);
                (previous, stats, track)
            })
            .await;
            if let Some(tiles) = weak.upgrade() {
                tiles.busy.set(false);
                if let Ok((cpu, stats, title)) = result {
                    tiles.previous.set(cpu);
                    if let (Some(label), Some(text)) = (&tiles.stats, stats) {
                        label.set_text(&text);
                    }
                    if let (Some(label), Some(text)) = (&tiles.track, title) {
                        label.set_text(&text);
                    }
                }
            }
        });
    }
}
