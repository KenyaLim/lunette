use crate::config::{Config, COLORS, LIGHT};
use gtk::{glib, prelude::*};
pub const MODES: [&str; 5] = ["Kustom", "Terang", "Gelap", "Sistem", "Jadwal"];
pub const PROFILES: [&str; 3] = ["Power Saver", "Balanced", "Smooth"];
pub const PRESETS: [(&str, [&str; 4]); 8] = [
    ("Gelap", ["#20202C", "#F9EDF5", "#F4B8D7", "#A9CBF9"]),
    ("Terang", LIGHT),
    (
        "Strawberry Milk",
        ["#FFF1F5", "#452136", "#F5A9C3", "#65416A"],
    ),
    (
        "Blueberry Cream",
        ["#EDF4FF", "#192E50", "#9DBCF9", "#39507B"],
    ),
    ("Cotton Candy", ["#F5B8D5", "#321E40", "#A9C9FF", "#443255"]),
    (
        "Vanilla Latte",
        ["#FFF8EC", "#372718", "#C8A98C", "#684D36"],
    ),
    ("Midnight", ["#171823", "#FAF7FF", "#ABA7FF", "#BCD8FF"]),
    ("Obsidian", ["#141414", "#FAFAFA", "#E5E5E5", "#BFBFBF"]),
];
pub fn minute(s: &str) -> Option<i32> {
    let (h, m) = s.split_once(':')?;
    if h.len() != 2 || m.len() != 2 || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m) = (h.parse::<i32>().ok()?, m.parse::<i32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}
fn daytime(now: i32, start: i32, end: i32) -> bool {
    if start <= end {
        (start..end).contains(&now)
    } else {
        now >= start || now < end
    }
}
pub fn resolve(c: &mut Config) {
    let light = match c.s("theme_mode") {
        "Terang" => true,
        "Gelap" => false,
        "Sistem" => !gtk::Settings::default().is_some_and(|s| {
            s.is_gtk_application_prefer_dark_theme()
                || s.gtk_theme_name()
                    .is_some_and(|s| s.to_lowercase().contains("dark"))
        }),
        "Jadwal" => {
            let Ok(d) = glib::DateTime::now_local() else {
                return;
            };
            daytime(
                d.hour() * 60 + d.minute(),
                minute(c.s("light_at")).unwrap_or(420),
                minute(c.s("dark_at")).unwrap_or(1140),
            )
        }
        _ => return,
    };
    for ((key, _), value) in COLORS.into_iter().zip(PRESETS[light as usize].1) {
        c.0[key] = value.into();
    }
}
fn luma(s: &str) -> f64 {
    [0.2126, 0.7152, 0.0722]
        .into_iter()
        .enumerate()
        .map(|(i, k)| {
            let x =
                u8::from_str_radix(&s[1 + i * 2..3 + i * 2], 16).unwrap_or_default() as f64 / 255.;
            k * if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        })
        .sum()
}
pub fn ink<'a>(bg: &str, accent: &'a str, fallback: &'a str) -> &'a str {
    let (a, b) = (luma(bg), luma(accent));
    if (a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5 {
        accent
    } else {
        fallback
    }
}
#[test]
fn schedule_and_contrast() {
    assert_eq!(minute("24:00"), None);
    assert!(daytime(20, 1200, 360));
    assert!(!daytime(360, 1200, 360));
    for (_, [bg, fg, _, secondary]) in PRESETS {
        for color in [fg, secondary] {
            assert_eq!(ink(bg, color, ""), color);
        }
    }
}
