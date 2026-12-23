//! Explicit user-level commands. Never edit Cinnamon's key bindings.
use crate::{
    config::{Config, COLORS, OPTIONS, REACTIONS},
    storage,
};
use gtk::{gio, glib, prelude::*};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};
pub const ACTIONS: [&str; 3] = ["island", "play-pause", "preferences"];
pub fn remote(action: &str) -> io::Result<()> {
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(io::Error::other)?;
    let args = (
        action,
        Vec::<glib::Variant>::new(),
        std::collections::HashMap::<String, glib::Variant>::new(),
    )
        .to_variant();
    bus.call_sync(
        Some("io.github.lunette.Desktop"),
        "/io/github/lunette/Panel",
        "org.gtk.Actions",
        "Activate",
        Some(&args),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        1500,
        gio::Cancellable::NONE,
    )
    .map_err(io::Error::other)?;
    Ok(())
}
fn autostart(dir: &Path, on: bool) -> io::Result<()> {
    let folder = dir
        .parent()
        .ok_or_else(|| io::Error::other("XDG"))?
        .join("autostart");
    let file = folder.join("lunette.desktop");
    match fs::read_to_string(&file) {
        Ok(text) if !text.lines().any(|line| line == "X-Lunette-Managed=true") => {
            return Err(io::Error::other("Autostart sudah ada"))
        }
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        Err(_) if !on => return Ok(()),
        _ => {}
    }
    if !on {
        return fs::remove_file(file);
    }
    let exe = std::env::current_exe()?;
    let name = exe
        .to_str()
        .filter(|s| !s.chars().any(char::is_control))
        .ok_or_else(|| io::Error::other("Path tidak didukung"))?;
    let mut escaped = String::new();
    for ch in name.chars() {
        if "\\\"`$".contains(ch) {
            escaped.push('\\');
        }
        if ch == '%' {
            escaped.push('%');
        }
        escaped.push(ch);
    }
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=Lunette\nExec=\"{}\"\nX-Lunette-Managed=true\n",
        escaped.replace('\\', "\\\\")
    );
    storage::replace(&folder, "lunette.desktop", text.as_bytes())
}
pub fn local(dir: &Path, action: &str, argument: Option<&std::ffi::OsStr>) -> io::Result<()> {
    if action == "--restore-planner" {
        return crate::reminders::Data::restore(dir);
    }
    let arg = argument.ok_or_else(|| io::Error::other("Argumen diperlukan"))?;
    let file = dir.join("config.json");
    let input = match fs::read_to_string(&file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => "{}".into(),
        result => result?,
    };
    let mut config = Config::load(&input);
    match action {
        "--autostart" if arg == "on" || arg == "off" => return autostart(dir, arg == "on"),
        "--export" => {
            let mut dest = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(arg)?;
            dest.write_all(&serde_json::to_vec_pretty(&config.0)?)?;
            return dest.sync_all();
        }
        "--import" => {
            let raw = fs::read_to_string(arg)?;
            let value: serde_json::Value = serde_json::from_str(&raw)?;
            let fields = value
                .as_object()
                .filter(|f| !f.is_empty())
                .ok_or_else(|| io::Error::other("JSON tidak valid"))?;
            for (key, v) in fields {
                if config.0.get(key).is_some() {
                    config.0[key] = v.clone();
                }
            }
            config = Config::parse(&config.0.to_string());
        }
        "--reset" => {
            let defaults = Config::parse("{}");
            let keys: Vec<_> = match arg.to_str() {
                Some("theme") => COLORS
                    .map(|x| x.0)
                    .into_iter()
                    .chain([
                        "theme_mode",
                        "light_at",
                        "dark_at",
                        "font_size",
                        "font_family",
                        "font_weight",
                        "opacity",
                        "background_opacity",
                        "transparency",
                    ])
                    .collect(),
                Some("position") => vec![
                    "position",
                    "monitor",
                    "offset_x",
                    "offset_y",
                    "width",
                    "height",
                    "expanded_width",
                    "radius",
                ],
                Some("mascot") => REACTIONS
                    .map(|x| x.0)
                    .into_iter()
                    .chain([
                        "bow",
                        "mascot_side",
                        "mascot_path",
                        "mascot_size",
                        "mascot_speed",
                        "mascot_frequency",
                        "mascot_intensity",
                        "mascot_skin",
                        "expression",
                        "sleep_seconds",
                    ])
                    .collect(),
                Some("widgets") => OPTIONS
                    .map(|x| x.0)
                    .into_iter()
                    .chain(["widgets", "compact_music", "preferred_player"])
                    .collect(),
                Some("events") => crate::events::OPTIONS.map(|x| x.0).to_vec(),
                _ => {
                    return Err(io::Error::other(
                        "theme | position | mascot | widgets | events",
                    ))
                }
            };
            for key in keys {
                config.0[key] = defaults.0[key].clone();
            }
        }
        _ => return Err(io::Error::other("Perintah tidak tersedia")),
    }
    if file.try_exists()? {
        storage::replace(dir, "config.before.json", input.as_bytes())?;
    }
    config.save(dir.to_owned())
}
pub fn fullscreen() -> bool {
    let query = |args: &[&str]| {
        std::process::Command::new("timeout")
            .args(["1", "xprop"])
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let Some(active) = query(&["-root", "_NET_ACTIVE_WINDOW"]) else {
        return false;
    };
    let Some(id) = active
        .split_whitespace()
        .last()
        .filter(|id| id.starts_with("0x") && *id != "0x0")
    else {
        return false;
    };
    query(&["-id", id, "_NET_WM_STATE"]).is_some_and(|s| s.contains("_NET_WM_STATE_FULLSCREEN"))
}
#[test]
fn round_trip_and_reset() {
    let root = std::env::temp_dir().join(format!("lunette-cli-{}", std::process::id()));
    let dir = root.join("lunette");
    fs::create_dir_all(&dir).unwrap();
    Config::parse(r#"{"height":45,"font_size":22}"#)
        .save(dir.clone())
        .unwrap();
    let export = dir.join("export");
    local(&dir, "--export", Some(export.as_os_str())).unwrap();
    local(&dir, "--reset", Some("position".as_ref())).unwrap();
    let read = || Config::load(&fs::read_to_string(dir.join("config.json")).unwrap());
    assert_eq!((read().n("height"), read().n("font_size")), (30, 22));
    local(&dir, "--import", Some(export.as_os_str())).unwrap();
    assert_eq!(read().n("height"), 45);
    autostart(&dir, true).unwrap();
    autostart(&dir, false).unwrap();
    fs::remove_dir_all(root).unwrap();
}
