//! One session-bus listener per panel. No idle player polling.
use glib::{ToVariant, Variant};
use gtk::{gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const BUS: &str = "org.freedesktop.DBus";
const PREFIX: &str = "org.mpris.MediaPlayer2.";
type Props = HashMap<String, Variant>;
#[derive(Default)]
struct Track {
    player: String,
    title: String,
    artist: String,
    playing: bool,
    art: String,
}
fn parse(player: String, p: Props) -> Option<Track> {
    let state = p.get("PlaybackStatus")?.str()?;
    if !matches!(state, "Playing" | "Paused") {
        return None;
    }
    let meta = p.get("Metadata")?.get::<Props>()?;
    let title = meta
        .get("xesam:title")?
        .str()?
        .trim()
        .replace(['\n', '\r'], " ");
    if title.is_empty() {
        return None;
    }
    let artist = meta
        .get("xesam:artist")
        .and_then(Variant::get::<Vec<String>>)
        .unwrap_or_default()
        .join(", ");
    Some(Track {
        player,
        title,
        artist,
        playing: state == "Playing",
        art: meta
            .get("mpris:artUrl")
            .and_then(Variant::str)
            .unwrap_or_default()
            .to_owned(),
    })
}
async fn call(
    bus: &gio::DBusConnection,
    name: &str,
    iface: &str,
    method: &str,
    args: Option<&Variant>,
) -> Option<Variant> {
    let path = if iface == BUS {
        "/org/freedesktop/DBus"
    } else {
        PATH
    };
    bus.call_future(
        Some(name),
        path,
        iface,
        method,
        args,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        900,
    )
    .await
    .ok()
}
async fn current(bus: &gio::DBusConnection) -> Option<Track> {
    let (names,) = call(bus, BUS, BUS, "ListNames", None)
        .await?
        .get::<(Vec<String>,)>()?;
    let mut paused = None;
    for name in names.into_iter().filter(|n| n.starts_with(PREFIX)) {
        let Some((p,)) = call(bus, &name, PROPS, "GetAll", Some(&(PLAYER,).to_variant()))
            .await
            .and_then(|v| v.get::<(Props,)>())
        else {
            continue;
        };
        if let Some(t) = parse(name, p) {
            if t.playing {
                return Some(t);
            }
            paused = Some(t);
        }
    }
    paused
}
pub struct Music {
    pub panel: RefCell<Option<gio::SimpleAction>>,
    mascot: Option<std::rc::Weak<crate::mascot::Mascot>>,
    pub summary: gtk::Revealer,
    cover: Option<Rc<crate::art::Cover>>,
    pub meter: Option<Rc<crate::spectrum::Meter>>,
    tracks: gtk::Stack,
    lines: [gtk::Label; 2],
    current_line: Cell<usize>,
    pub card: gtk::Box,
    title: gtk::Label,
    artist: gtk::Label,
    play: gtk::Button,
    active: RefCell<String>,
    busy: Cell<bool>,
    dirty: Cell<bool>,
    signals: RefCell<Option<(gio::DBusConnection, Vec<gio::SignalSubscriptionId>)>>,
}
impl Drop for Music {
    fn drop(&mut self) {
        if let Some((bus, ids)) = self.signals.take() {
            for id in ids {
                bus.signal_unsubscribe(id);
            }
        }
    }
}
fn line(name: &str) -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_widget_name(name);
    label.set_xalign(0.);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_single_line_mode(true);
    label
}
impl Music {
    pub fn new(
        c: &crate::config::Config,
        mascot: Option<std::rc::Weak<crate::mascot::Mascot>>,
    ) -> Rc<Self> {
        let chars = c.n("track_chars");
        let ms = c.duration(350);
        let cover =
            (c.0["album_art"] == true).then(|| crate::art::Cover::new(c.0["online_art"] == true));
        let meter =
            (c.0["visualizer"] == true).then(|| crate::spectrum::Meter::new(c, mascot.clone()));
        let compact = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        if let Some(art) = &cover {
            compact.add(&art.small);
            top.add(&art.large);
        }
        let summary = gtk::Revealer::new();
        summary.set_transition_duration(ms);
        summary.set_transition_type(gtk::RevealerTransitionType::SlideRight);
        let tracks = gtk::Stack::new();
        tracks.set_transition_duration(c.duration(225));
        tracks.set_transition_type(gtk::StackTransitionType::Crossfade);
        tracks.set_homogeneous(false);
        tracks.set_interpolate_size(true);
        let lines = [line("now-playing"), line("now-playing")];
        for label in &lines {
            label.set_max_width_chars(chars);
            tracks.add(label);
        }
        compact.add(&tracks);
        if let Some(s) = &meter {
            if c.0["compact_visualizer"] == true {
                compact.add(&s.small);
            }
        }
        summary.add(&compact);
        summary.show_all();
        let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
        card.add(&top);
        if let Some(s) = &meter {
            card.add(&s.large);
        }
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let title = line("song");
        let artist = line("artist");
        text.add(&title);
        text.add(&artist);
        text.set_valign(gtk::Align::Center);
        top.pack_start(&text, true, true, 3);
        let play = gtk::Button::new();
        let music = Rc::new(Self {
            panel: RefCell::default(),
            mascot,
            summary,
            cover,
            meter,
            tracks,
            lines,
            current_line: Cell::new(0),
            card,
            title,
            artist,
            play,
            active: RefCell::default(),
            busy: Cell::default(),
            dirty: Cell::default(),
            signals: RefCell::default(),
        });
        for (method, icon, hint) in [
            ("Previous", "media-skip-backward-symbolic", "Sebelumnya"),
            ("PlayPause", "media-playback-start-symbolic", "Putar / jeda"),
            ("Next", "media-skip-forward-symbolic", "Berikutnya"),
        ] {
            let b = if method == "PlayPause" {
                music.play.clone()
            } else {
                gtk::Button::new()
            };
            b.set_image(Some(&gtk::Image::from_icon_name(
                Some(icon),
                gtk::IconSize::Button,
            )));
            b.set_always_show_image(true);
            b.set_tooltip_text(Some(hint));
            let weak = Rc::downgrade(&music);
            b.connect_clicked(move |_| {
                let Some(m) = weak.upgrade() else { return };
                let Some((bus, _)) = &*m.signals.borrow() else {
                    return;
                };
                let name = m.active.borrow().clone();
                if name.is_empty() {
                    return;
                }
                let bus = bus.clone();
                glib::MainContext::default().spawn_local(async move {
                    call(&bus, &name, PLAYER, method, None).await;
                });
            });
            b.set_valign(gtk::Align::Center);
            if method == "PlayPause" {
                b.set_widget_name("play-pause");
            }
            top.add(&b);
        }
        music.show(None);
        let weak = Rc::downgrade(&music);
        glib::MainContext::default().spawn_local(async move {
            let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else {
                return;
            };
            let Some(m) = weak.upgrade() else { return };
            let w = weak.clone();
            let props = bus.signal_subscribe(
                None,
                Some(PROPS),
                Some("PropertiesChanged"),
                Some(PATH),
                Some(PLAYER),
                gio::DBusSignalFlags::NONE,
                move |_, _, _, _, _, args| {
                    if let Some(m) = w.upgrade() {
                        if let Some(changes) =
                            args.try_child_value(1).and_then(|v| v.get::<Props>())
                        {
                            if changes.contains_key("Metadata")
                                || changes.contains_key("PlaybackStatus")
                            {
                                m.update()
                            }
                        }
                    }
                },
            );
            let owner = bus.signal_subscribe(
                Some(BUS),
                Some(BUS),
                Some("NameOwnerChanged"),
                None,
                None,
                gio::DBusSignalFlags::NONE,
                move |_, _, _, _, _, args| {
                    if args
                        .child_value(0)
                        .str()
                        .is_some_and(|s| s.starts_with(PREFIX))
                    {
                        if let Some(m) = weak.upgrade() {
                            m.update()
                        }
                    }
                },
            );
            m.signals.replace(Some((bus, vec![props, owner])));
            m.update();
        });
        music
    }
    fn update(self: &Rc<Self>) {
        if self.busy.replace(true) {
            self.dirty.set(true);
            return;
        }
        let bus = self.signals.borrow().as_ref().unwrap().0.clone();
        let weak = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let t = current(&bus).await;
            if let Some(m) = weak.upgrade() {
                m.show(t);
                m.busy.set(false);
                if m.dirty.take() {
                    m.update()
                }
            }
        });
    }
    fn show(&self, t: Option<Track>) {
        self.card.set_sensitive(t.is_some());
        let t = t.unwrap_or_default();
        self.active.replace(t.player);
        if let Some(m) = self.mascot.as_ref().and_then(|w| w.upgrade()) {
            m.playing(t.playing);
        }
        if let Some(c) = &self.cover {
            c.load(t.art);
        }
        if let Some(m) = &self.meter {
            m.playing(t.playing);
        }
        self.title.set_tooltip_text(Some(&t.title));

        let artist = if t.artist.is_empty() {
            String::new()
        } else {
            format!(" · {}", t.artist)
        };
        if let Some(action) = self.panel.borrow().as_ref() {
            let title = if t.playing {
                format!("{}{}", t.title, artist)
                    .chars()
                    .take(120)
                    .collect::<String>()
            } else {
                String::new()
            };
            action.set_state(&title.to_variant());
        }
        if t.playing {
            let text = format!(
                "{}{}{}",
                if self.cover.is_some() { "" } else { "♫  " },
                t.title,
                artist
            );
            let idx = self.current_line.get();
            if self.lines[idx].text() != text {
                let next = 1 - idx;
                self.lines[next].set_text(&text);
                self.tracks.set_visible_child(&self.lines[next]);
                self.current_line.set(next);
            }
        }
        self.summary.set_reveal_child(t.playing);
        self.title.set_text(if t.title.is_empty() {
            "Belum ada musik"
        } else {
            &t.title
        });
        self.artist.set_text(if !t.artist.is_empty() {
            &t.artist
        } else if t.playing {
            "Sedang diputar"
        } else if !t.title.is_empty() {
            "Dijeda"
        } else {
            "Spotify  /  Browser"
        });
        let icon = if t.playing {
            "media-playback-pause-symbolic"
        } else {
            "media-playback-start-symbolic"
        };
        self.play.set_image(Some(&gtk::Image::from_icon_name(
            Some(icon),
            gtk::IconSize::Button,
        )));
    }
}
#[test]
fn metadata() {
    let meta = Props::from([
        ("xesam:title".into(), "Sore".to_variant()),
        ("mpris:artUrl".into(), "file:///tmp/test.png".to_variant()),
        ("xesam:artist".into(), vec!["A", "B"].to_variant()),
    ]);
    let mut p = Props::from([
        ("PlaybackStatus".into(), "Playing".to_variant()),
        ("Metadata".into(), meta.to_variant()),
    ]);
    let t = parse("demo".into(), p.clone()).unwrap();
    assert!(t.playing);
    assert_eq!(t.art, "file:///tmp/test.png");
    assert_eq!(t.artist, "A, B");
    p.insert("PlaybackStatus".into(), "Stopped".to_variant());
    assert!(parse("demo".into(), p).is_none());
}
