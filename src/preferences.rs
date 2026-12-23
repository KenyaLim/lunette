use crate::config::*;
use gtk::{gdk, glib, prelude::*, ResponseType};
use serde_json::{json, Value};

type Reader = (&'static str, Box<dyn Fn() -> Value>);

fn page(tabs: &gtk::Notebook, name: &str) -> gtk::Grid {
    let grid = gtk::Grid::builder()
        .column_spacing(14)
        .row_spacing(9)
        .margin(14)
        .build();
    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.add(&grid);
    tabs.append_page(&scroll, Some(&gtk::Label::new(Some(name))));
    grid
}
fn field(grid: &gtk::Grid, label: &str, item: &impl IsA<gtk::Widget>) {
    let row = grid.children().len() as i32 / 2;
    let title = gtk::Label::new(Some(label));
    title.set_xalign(0.);
    title.set_hexpand(true);
    grid.attach(&title, 0, row, 1, 1);
    grid.attach(item, 1, row, 1, 1);
}
pub fn open(parent: &gtk::Window, c: Config, apply: impl Fn(Config) + 'static) {
    open_in(parent, c, directory(), apply);
}

pub fn open_in(
    parent: &gtk::Window,
    c: Config,
    dir: std::path::PathBuf,
    apply: impl Fn(Config) + 'static,
) {
    let dialog = gtk::Dialog::with_buttons(
        Some("Preferensi Lunette"),
        Some(parent),
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        &[
            ("Batal", ResponseType::Cancel),
            ("Simpan", ResponseType::Ok),
        ],
    );
    dialog.set_default_size(510, 540);
    dialog.set_widget_name("preferences");
    let tabs = gtk::Notebook::new();
    tabs.set_scrollable(true);
    dialog.content_area().pack_start(&tabs, true, true, 6);
    let grid = page(&tabs, "Widget");
    let mut checks = vec![];
    let mut order = WIDGETS;
    let enabled = c.keys();
    order.sort_by_key(|key| {
        enabled
            .iter()
            .position(|value| value == key)
            .unwrap_or(WIDGETS.len())
    });
    let mut positions = vec![];
    for (idx, key) in order.into_iter().enumerate() {
        let check = gtk::Switch::new();
        check.set_active(c.keys().contains(&key));
        let item = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let rank = gtk::SpinButton::with_range(1., WIDGETS.len() as f64, 1.);
        rank.set_value((idx + 1) as f64);
        rank.set_tooltip_text(Some(
            "Urutan dari atas. Nomor sama mengikuti urutan sebelumnya.",
        ));
        item.add(&rank);
        item.add(&check);
        positions.push((key, rank));
        field(
            &grid,
            match key {
                "clock" => "Jam & tanggal",
                "media" => "Musik",
                "calendar" => "Google Calendar",
                _ => "Sistem",
            },
            &item,
        );
        checks.push((key, check));
    }
    let mut fields: Vec<Reader> = vec![];
    let compact = gtk::Switch::new();
    compact.set_active(c.0["compact_music"] == true);
    field(&grid, "Lagu saat ringkas", &compact);
    fields.push((
        "compact_music",
        Box::new(move || json!(compact.is_active())),
    ));
    let top = gtk::Switch::new();
    top.set_active(c.0["always_on_top"] == true);
    field(&grid, "Selalu di atas", &top);
    fields.push(("always_on_top", Box::new(move || json!(top.is_active()))));
    for (key, label, list) in [
        ("clock_format", "Jam", &CLOCK[..]),
        ("position", "Posisi", &POS[..]),
    ] {
        let combo = gtk::ComboBoxText::new();
        for choice in list {
            combo.append(Some(choice), choice);
        }
        combo.set_active_id(Some(c.s(key)));
        field(&grid, label, &combo);
        fields.push((
            key,
            Box::new(move || json!(combo.active_id().unwrap().as_str())),
        ));
    }
    let grid = page(&tabs, "Alat");
    for (key, label) in OPTIONS {
        let check = gtk::Switch::new();
        check.set_active(c.0[key] == true);
        field(&grid, label, &check);
        fields.push((key, Box::new(move || json!(check.is_active()))));
    }
    let mascot = page(&tabs, "Maskot");
    for (key, label) in REACTIONS {
        let check = gtk::Switch::new();
        check.set_active(c.0[key] == true);
        field(&mascot, label, &check);
        fields.push((key, Box::new(move || json!(check.is_active()))));
    }
    let skin = gtk::ComboBoxText::new();
    for (key, label, choices) in [
        ("mascot_skin", "Desain", &SKINS[..]),
        ("mascot_side", "Posisi", &SIDES[..]),
        ("expression", "Ekspresi", &FACES[..]),
    ] {
        let selector = if key == "mascot_skin" {
            skin.clone()
        } else {
            gtk::ComboBoxText::new()
        };
        for value in choices {
            selector.append(Some(value), value);
        }
        selector.set_active_id(Some(c.s(key)));
        field(&mascot, label, &selector);
        fields.push((
            key,
            Box::new(move || json!(selector.active_id().unwrap().as_str())),
        ));
    }
    let choose = gtk::FileChooserButton::new("Pilih PNG atau JPEG", gtk::FileChooserAction::Open);
    choose.set_width_chars(16);
    let filter = gtk::FileFilter::new();
    filter.add_mime_type("image/png");
    filter.add_mime_type("image/jpeg");
    choose.add_filter(filter);
    let prev = c.s("mascot_path").to_owned();
    if !prev.is_empty() {
        choose.set_filename(&prev);
    }
    choose.connect_file_set(move |_| {
        skin.set_active_id(Some(SKINS[1]));
    });
    field(&mascot, "Gambar lokal (≤ 5 MiB)", &choose);
    fields.push((
        "mascot_path",
        Box::new(move || {
            json!(choose
                .filename()
                .and_then(|p| p.to_str().map(str::to_owned))
                .unwrap_or_else(|| prev.clone()))
        }),
    ));
    let grid = page(&tabs, "Ukuran & posisi");
    let animate = gtk::Switch::new();
    animate.set_active(c.0["animations"] == true);
    field(&grid, "Aktifkan animasi", &animate);
    fields.push(("animations", Box::new(move || json!(animate.is_active()))));
    let labels = [
        "Monitor (-1 utama)",
        "Geser X",
        "Geser Y",
        "Lebar ringkas",
        "Tinggi tombol",
        "Lebar terbuka",
        "Radius",
        "Opasitas (%)",
        "Huruf (px)",
        "Metrik (detik)",
        "Latar (%)",
        "Animasi (ms, 0 mati)",
        "Panjang lagu (karakter)",
        "Kalender (menit)",
        "Ukuran (px)",
        "Kecepatan (%)",
        "Tidur setelah (detik)",
    ];
    for ((key, _, min, max), label) in NUM.into_iter().zip(labels) {
        let spin = gtk::SpinButton::with_range(min as f64, max as f64, 1.);
        spin.set_value(c.n(key) as f64);
        field(
            if key.starts_with("mascot_") || key == "sleep_seconds" {
                &mascot
            } else {
                &grid
            },
            label,
            &spin,
        );
        fields.push((key, Box::new(move || json!(spin.value_as_int()))));
    }
    let grid = page(&tabs, "Tema");
    let presets = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    field(&grid, "Palet", &presets);
    let font = gtk::FontButton::new();
    font.set_font(&format!("{} 11", c.s("font_family")));
    font.set_show_size(false);
    field(&grid, "Jenis huruf", &font);
    let weight = gtk::ComboBoxText::new();
    for name in WEIGHTS {
        weight.append(Some(name), name);
    }
    weight.set_active_id(Some(c.s("font_weight")));
    field(&grid, "Ketebalan huruf", &weight);
    fields.push((
        "font_weight",
        Box::new(move || json!(weight.active_id().unwrap().as_str())),
    ));
    let old = c.s("font_family").to_owned();
    fields.push((
        "font_family",
        Box::new(move || {
            json!(font
                .font_desc()
                .and_then(|d| d.family())
                .map(|s| s.to_string())
                .unwrap_or_else(|| old.clone()))
        }),
    ));
    let mut picks = vec![];
    for (key, _) in COLORS {
        let picker = gtk::ColorButton::with_rgba(&c.s(key).parse::<gdk::RGBA>().unwrap());
        field(
            &grid,
            match key {
                "foreground" => "Teks",
                "accent" => "Aksen",
                "secondary" => "Sekunder",
                _ => "Latar",
            },
            &picker,
        );
        picks.push(picker.clone());
        fields.push((
            key,
            Box::new(move || {
                let color = picker.rgba();
                let rgb =
                    [color.red(), color.green(), color.blue()].map(|v| (v * 255.).round() as u8);
                json!(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]))
            }),
        ));
    }
    for (name, palette) in [("Gelap", COLORS.map(|(_, color)| color)), ("Terang", LIGHT)] {
        let b = gtk::Button::with_label(name);
        let colors = picks.clone();
        b.connect_clicked(move |_| {
            for (picker, hex) in colors.iter().zip(palette) {
                picker.set_rgba(&hex.parse().unwrap());
            }
        });
        presets.add(&b);
    }
    let apply = std::rc::Rc::new(apply);
    dialog.connect_response(move |d, response| {
        if !d.is_sensitive() {
            return;
        }
        if response == ResponseType::DeleteEvent {
            return;
        }
        if response != ResponseType::Ok {
            d.close();
            return;
        }
        let mut data = c.0.clone();
        for (key, read) in &fields {
            data[*key] = read();
        }
        let mut ranked = positions.clone();
        ranked.sort_by_key(|(_, spin)| spin.value_as_int());
        let mut order: Vec<_> = ranked.into_iter().map(|(key, _)| key).collect();
        order.retain(|k| {
            checks
                .iter()
                .any(|(name, check)| name == k && check.is_active())
        });
        data["widgets"] = json!(order);
        let next = Config::parse(&data.to_string());
        let save = next.clone();
        let dir = dir.clone();
        let apply = apply.clone();
        let d = d.clone();
        d.set_sensitive(false);
        glib::MainContext::default().spawn_local(async move {
            match gtk::gio::spawn_blocking(move || save.save(dir)).await {
                Ok(Ok(())) => {
                    apply(next);
                    d.close();
                }
                _ => {
                    d.set_sensitive(true);
                    d.set_title("Gagal menyimpan config.json");
                }
            }
        });
    });
    dialog.show_all();
}
