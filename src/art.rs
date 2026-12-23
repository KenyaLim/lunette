//! Resolve MPRIS artwork off the UI thread. Only the current cover stays in memory.
use gtk::{
    gdk::prelude::GdkContextExt,
    gdk_pixbuf::{Colorspace, Pixbuf},
    gio, glib,
    prelude::*,
};
use std::{cell::RefCell, fs, io::Read, process::Command, rc::Rc};
const MAX: u64 = 5 * 1024 * 1024;

fn trusted(url: &str) -> bool {
    let Some((host, _)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return false;
    };
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return false;
    }
    [
        "scdn.co",
        "spotifycdn.com",
        "ytimg.com",
        "ggpht.com",
        "googleusercontent.com",
        "mzstatic.com",
        "dzcdn.net",
        "sndcdn.com",
        "lastfm.freetls.fastly.net",
    ]
    .iter()
    .any(|domain| host == *domain || host.strip_suffix(domain).is_some_and(|h| h.ends_with('.')))
}
fn bytes(url: &str, online: bool) -> Option<Vec<u8>> {
    if url.len() > 4096 || url.chars().any(char::is_control) {
        return None;
    }
    let data = if url.starts_with("file:///") {
        let (path, host) = glib::filename_from_uri(url).ok()?;
        if host.is_some() || !path.is_absolute() {
            return None;
        }
        let meta = fs::metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > MAX {
            return None;
        }
        let mut buf = Vec::new();
        fs::File::open(path)
            .ok()?
            .take(MAX + 1)
            .read_to_end(&mut buf)
            .ok()?;
        buf
    } else if online && trusted(url) {
        let result = Command::new("curl")
            .args([
                "-q",
                "--globoff",
                "--proto",
                "=https",
                "--silent",
                "--fail",
                "--max-time",
                "6",
                "--max-filesize",
                "5242880",
                "--",
                url,
            ])
            .output()
            .ok()?;
        if !result.status.success() {
            return None;
        }
        result.stdout
    } else {
        return None;
    };
    (data.len() <= MAX as usize
        && (data.starts_with(b"\x89PNG\r\n\x1a\n") || data.starts_with(&[255, 216, 255])))
    .then_some(data)
}

pub(crate) fn local(path: &str) -> Option<Pixels> {
    let url = glib::filename_to_uri(path, None).ok()?;
    Pixels::decode(bytes(&url, false)?)
}
pub(crate) struct Pixels {
    data: glib::Bytes,
    alpha: bool,
    stride: i32,
    width: i32,
    height: i32,
}
impl Pixels {
    fn decode(data: Vec<u8>) -> Option<Self> {
        let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(data));
        let p =
            Pixbuf::from_stream_at_scale(&stream, 160, 160, true, gio::Cancellable::NONE).ok()?;
        Some(Self {
            data: p.read_pixel_bytes(),
            alpha: p.has_alpha(),
            stride: p.rowstride(),
            width: p.width(),
            height: p.height(),
        })
    }
    pub(crate) fn image(self) -> Pixbuf {
        Pixbuf::from_bytes(
            &self.data,
            Colorspace::Rgb,
            self.alpha,
            8,
            self.width,
            self.height,
            self.stride,
        )
    }
}
pub struct Cover {
    pub small: gtk::DrawingArea,
    pub large: gtk::DrawingArea,
    image: RefCell<Option<Pixbuf>>,
    pub accent: Option<gtk::CssProvider>,
    url: RefCell<String>,
    generation: std::cell::Cell<u64>,
    online: bool,
}
impl Cover {
    pub fn new(online: bool, accent: bool) -> Rc<Self> {
        let cover = Rc::new(Self {
            small: gtk::DrawingArea::new(),
            large: gtk::DrawingArea::new(),
            image: RefCell::default(),
            accent: accent.then(gtk::CssProvider::new),
            url: RefCell::default(),
            generation: Default::default(),
            online,
        });
        for (area, size) in [(&cover.small, 16), (&cover.large, 60)] {
            area.set_size_request(size, size);
            area.set_valign(gtk::Align::Center);
            area.set_widget_name("album-art");
            let weak = Rc::downgrade(&cover);
            area.connect_draw(move |area, cr| {
                let Some(c) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                let s = size as f64;
                let r = s * 0.18;
                let _ = cr.save();
                for (i, (x, y)) in [(s - r, r), (s - r, s - r), (r, s - r), (r, r)]
                    .into_iter()
                    .enumerate()
                {
                    let q = std::f64::consts::FRAC_PI_2;
                    cr.arc(x, y, r, (i as f64 - 1.) * q, i as f64 * q);
                }
                cr.close_path();
                cr.clip();
                if let Some(p) = c.image.borrow().as_ref() {
                    let scale = s / (p.width().min(p.height()) as f64);
                    cr.translate(
                        (s - p.width() as f64 * scale) / 2.,
                        (s - p.height() as f64 * scale) / 2.,
                    );
                    cr.scale(scale, scale);
                    cr.set_source_pixbuf(p, 0., 0.);
                    let _ = cr.paint();
                } else {
                    let color = area.style_context().color(area.state_flags());
                    GdkContextExt::set_source_rgba(cr, &color);
                    cr.arc(s / 2., s / 2., s * 0.45, 0., std::f64::consts::TAU);
                    let _ = cr.fill();
                    cr.set_source_rgb(0.14, 0.12, 0.19);
                    cr.arc(s / 2., s / 2., s * 0.19, 0., std::f64::consts::TAU);
                    let _ = cr.fill();
                    GdkContextExt::set_source_rgba(cr, &color);
                    cr.arc(s / 2., s / 2., s * 0.05, 0., std::f64::consts::TAU);
                    let _ = cr.fill();
                }
                let _ = cr.restore();
                glib::Propagation::Proceed
            });
        }
        cover
    }
    fn set(&self, image: Option<Pixbuf>) {
        if let Some(css) = &self.accent {
            if let Some(p) = &image {
                let pixels = p.read_pixel_bytes();
                let mut rgb = [0u64; 3];
                let mut count = 0;
                for y in (0..p.height()).step_by(6) {
                    for x in (0..p.width()).step_by(6) {
                        let i = (y * p.rowstride() + x * p.n_channels()) as usize;
                        if p.has_alpha() && pixels[i + 3] < 128 {
                            continue;
                        }
                        for j in 0..3 {
                            rgb[j] += pixels[i + j] as u64;
                        }
                        count += 1;
                    }
                }
                if count > 0 {
                    let [r, g, b] = rgb.map(|v| v / count);
                    let _ = css.load_from_data(
                        format!("#play-pause {{background:rgba({r},{g},{b},0.36);}}").as_bytes(),
                    );
                }
            } else {
                let _ = css.load_from_data(b"");
            }
        }
        self.image.replace(image);
        self.small.queue_draw();
        self.large.queue_draw();
    }
    pub fn load(self: &Rc<Self>, url: String) {
        if *self.url.borrow() == url {
            return;
        }
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        self.url.replace(url.clone());
        self.set(None);
        if url.is_empty() {
            return;
        }
        let weak = Rc::downgrade(self);
        let online = self.online;
        glib::MainContext::default().spawn_local(async move {
            let source = url.clone();
            let pixels =
                gio::spawn_blocking(move || bytes(&source, online).and_then(Pixels::decode))
                    .await
                    .ok()
                    .flatten();
            if let Some(c) = weak.upgrade() {
                if c.generation.get() == generation {
                    c.set(pixels.map(Pixels::image));
                }
            }
        });
    }
}
#[test]
fn remote_policy() {
    assert!(trusted("https://i.scdn.co/image/album"));
    assert!(trusted("https://i.ytimg.com/vi/a.jpg"));
    for url in [
        "http://i.scdn.co/a",
        "https://evilscdn.co/a",
        "https://127.0.0.1/a",
        "https://i.scdn.co@host/a",
        "https://i.scdn.co:443/a",
    ] {
        assert!(!trusted(url));
    }
    assert!(bytes("https://i.scdn.co/image/album", false).is_none());
    assert!(bytes("file:///dev/zero", false).is_none());
}

#[test]
fn local_thumbnail() {
    let path = std::env::temp_dir().join(format!("lunette art {}.png", std::process::id()));
    let p = Pixbuf::new(Colorspace::Rgb, true, 8, 256, 128).unwrap();
    p.fill(0x91abdcff);
    let file = p.save_to_bufferv("png", &[]).unwrap();
    fs::write(&path, file).unwrap();
    let url = glib::filename_to_uri(&path, None).unwrap();
    let decoded = Pixels::decode(bytes(&url, false).unwrap()).unwrap().image();
    fs::remove_file(path).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (160, 80));
    assert!(Pixels::decode(vec![0, 1, 2]).is_none());
}
