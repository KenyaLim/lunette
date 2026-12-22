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
    dialog.set_default_size(390, 480);
    let tabs = gtk::Notebook::new();
    dialog.content_area().pack_start(&tabs, true, true, 6);
    let grid = page(&tabs, "Widget");
    let mut checks = vec![];
    for key in WIDGETS {
        let check = gtk::Switch::new();
        check.set_active(c.keys().contains(&key));
        field(
            &grid,
            match key {
                "clock" => "Jam & tanggal",
                "media" => "Musik",
                "calendar" => "Google Calendar",
                _ => "Sistem",
            },
            &check,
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
    let grid = page(&tabs, "Ukuran & posisi");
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
    ];
    for ((key, _, min, max), label) in NUM.into_iter().zip(labels) {
        let spin = gtk::SpinButton::with_range(min as f64, max as f64, 1.);
        spin.set_value(c.n(key) as f64);
        field(&grid, label, &spin);
        fields.push((key, Box::new(move || json!(spin.value_as_int()))));
    }
    let grid = page(&tabs, "Warna");
    for (key, _) in COLORS {
        let picker = gtk::ColorButton::with_rgba(&c.s(key).parse::<gdk::RGBA>().unwrap());
        field(&grid, key, &picker);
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
        let mut order = c.keys();
        for key in WIDGETS {
            if !order.contains(&key) {
                order.push(key);
            }
        }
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
