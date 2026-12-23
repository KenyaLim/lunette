//! Small vector illustrations, decoded only when building the dashboard.
use gtk::{gdk_pixbuf::Pixbuf, gio, glib};
fn load(name: &str, size: i32) -> Option<Pixbuf> {
    let data: &[u8] = match name {
        "home" => include_bytes!("../assets/icons/home.svg"),
        "tasks" => include_bytes!("../assets/icons/tasks.svg"),
        "focus" => include_bytes!("../assets/icons/focus.svg"),
        "world" => include_bytes!("../assets/icons/world.svg"),
        "notes" => include_bytes!("../assets/icons/notes.svg"),
        "calendar" => include_bytes!("../assets/icons/calendar.svg"),
        _ => return None,
    };
    Pixbuf::from_stream_at_scale(
        &gio::MemoryInputStream::from_bytes(&glib::Bytes::from_static(data)),
        size,
        size,
        true,
        gio::Cancellable::NONE,
    )
    .ok()
}
pub fn illustration(name: &str, size: i32) -> gtk::Image {
    gtk::Image::from_pixbuf(load(name, size).as_ref())
}
#[test]
fn tab_images() {
    for name in ["home", "tasks", "focus", "notes", "world", "calendar"] {
        assert_eq!(load(name, 28).unwrap().width(), 28);
    }
}
