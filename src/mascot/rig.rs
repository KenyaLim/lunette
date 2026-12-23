//! The bundled SVG is the editable rig. Decode named layers once per widget.
use gtk::{cairo::Context, gdk::prelude::GdkContextExt, gdk_pixbuf::Pixbuf, gio, glib};
use std::f64::consts::TAU;

#[derive(Default, Clone, Copy)]
pub struct Pose {
    pub rise: f64,
    pub lean: f64,
    pub stretch: f64,
    pub ears: f64,
    pub eyes: f64,
    pub smile: f64,
    pub wave: f64,
}
impl Pose {
    pub fn near(self, b: Self) -> bool {
        [
            self.rise - b.rise,
            self.lean - b.lean,
            self.stretch - b.stretch,
            self.eyes - b.eyes,
            self.smile - b.smile,
            self.wave - b.wave,
            self.ears - b.ears,
        ]
        .iter()
        .all(|x| x.abs() < 0.002)
    }
    pub fn approach(&mut self, goal: Self, k: f64) {
        let blend = |a: &mut f64, b: f64| *a += (b - *a) * k;
        blend(&mut self.rise, goal.rise);
        blend(&mut self.lean, goal.lean);
        blend(&mut self.stretch, goal.stretch);
        blend(&mut self.ears, goal.ears);
        blend(&mut self.eyes, goal.eyes);
        blend(&mut self.smile, goal.smile);
        blend(&mut self.wave, goal.wave);
    }
}

pub trait Renderer {
    fn paint(&self, ctx: &Context, p: Pose);
}
pub struct Bunny(Vec<Pixbuf>);
pub struct Picture(pub Pixbuf);

fn layer(id: &str, size: i32) -> Option<Pixbuf> {
    const SVG: &str = include_str!("../../assets/mimi.svg");
    let header = SVG.lines().next()?;
    let body = SVG
        .split_once(&format!("<g id=\"{id}\">"))?
        .1
        .split_once("</g>")?
        .0;
    let defs = SVG.split_once("<defs>")?.1;
    let data = glib::Bytes::from_owned(format!("{header}{body}<defs>{defs}").into_bytes());
    Pixbuf::from_stream_at_scale(
        &gio::MemoryInputStream::from_bytes(&data),
        size,
        size,
        true,
        gio::Cancellable::NONE,
    )
    .ok()
}
impl Bunny {
    pub fn new(size: i32) -> Option<Self> {
        let layers = [
            "left-ear",
            "right-ear",
            "body",
            "feet",
            "paw-left",
            "paw-right",
            "cheeks",
            "eyes",
            "nose",
        ];
        Some(Self(
            layers
                .into_iter()
                .map(|id| layer(id, size))
                .collect::<Option<_>>()?,
        ))
    }
}
fn pivot(ctx: &Context, x: f64, y: f64, angle: f64) {
    ctx.translate(x, y);
    ctx.rotate(angle);
    ctx.translate(-x, -y);
}
fn image(ctx: &Context, pix: &Pixbuf) {
    ctx.set_source_pixbuf(pix, 0., 0.);
    ctx.source().set_filter(gtk::cairo::Filter::Bilinear);
    let _ = ctx.paint();
}
// Coordinates are relative to the top right of the panel. Underpaint
// half a logical pixel so the two antialiased edges meet even at 1x.
pub fn clip_corners(ctx: &Context, height: f64, radius: f64) {
    use std::f64::consts::FRAC_PI_2;
    let inner = (radius - 0.5).max(0.);
    ctx.new_path();
    ctx.move_to(0., 0.);
    ctx.line_to(-radius, 0.);
    ctx.arc(-radius, radius, inner, -FRAC_PI_2, 0.);
    ctx.line_to(0., radius);
    ctx.close_path();
    ctx.move_to(0., height);
    ctx.line_to(-radius, height);
    ctx.arc_negative(-radius, height - radius, inner, FRAC_PI_2, 0.);
    ctx.line_to(0., height - radius);
    ctx.close_path();
    ctx.clip();
}

// Clip the body at the island edge without changing the button allocation.
pub fn peek(ctx: &Context, side: &str) {
    if side == "Kanan" {
        // Anchor the hips behind the right edge and lean the face just
        // far enough out to show both eyes. Keep the ears pointing up.
        ctx.translate(31., 160.);
        ctx.rotate(0.18);
        ctx.scale(1.10, 1.10);
        ctx.translate(-96., -158.);
        return;
    }
    if side == "Bawah" {
        ctx.translate(96., 0.);
        ctx.rotate(std::f64::consts::PI);
    } else {
        ctx.translate(96., 192.);
    }
    ctx.scale(1.31, 1.31);
    ctx.translate(-96., -128.);
}

fn head(ctx: &Context, p: Pose) {
    ctx.translate(0., -p.rise);
    pivot(ctx, 96., 158., p.lean);
    ctx.translate(96., 177.);
    ctx.scale(1. - p.stretch * 0.45, 1. + p.stretch);
    ctx.translate(-96., -177.);
}

impl Renderer for Bunny {
    fn paint(&self, ctx: &Context, p: Pose) {
        let _ = ctx.save();
        head(ctx, p);
        for (i, pix) in self.0.iter().enumerate() {
            if matches!(i, 3..=5) {
                continue;
            }
            let _ = ctx.save();
            match i {
                0 => pivot(ctx, 75., 66., -p.ears),
                1 => pivot(ctx, 117., 66., p.ears),

                7 => {
                    ctx.set_source_rgb(0.28, 0.17, 0.18);
                    ctx.set_line_width(3.6);
                    ctx.set_line_cap(gtk::cairo::LineCap::Round);
                    for x in [77., 115.] {
                        let y = 92.;
                        let change = p.smile - p.eyes;
                        if change.abs() > 0.02 {
                            ctx.move_to(x - 4., y + change * 2.);
                            ctx.curve_to(
                                x - 2.,
                                y - change * 3.,
                                x + 2.,
                                y - change * 3.,
                                x + 4.,
                                y + change * 2.,
                            );
                            let _ = ctx.stroke();
                        }
                    }
                    ctx.translate(96., 92.);
                    ctx.scale(1.4, (1. - p.eyes.max(p.smile)).max(0.01) * 1.4);
                    ctx.translate(-96., -92.);
                }
                _ => {}
            }
            let scale = 192. / pix.width() as f64;
            ctx.scale(scale, scale);
            image(ctx, pix);
            let _ = ctx.restore();
        }
        let _ = ctx.restore();
        for (i, x) in [(4, 71.), (5, 121.)] {
            let _ = ctx.save();
            ctx.translate(if i == 4 { -10. } else { 10. }, -15.);
            if i == 5 {
                pivot(ctx, x, 132., -p.wave);
            }
            let scale = 192. / self.0[i].width() as f64;
            ctx.scale(scale, scale);
            image(ctx, &self.0[i]);
            let _ = ctx.restore();
        }
    }
}
impl Renderer for Picture {
    fn paint(&self, ctx: &Context, p: Pose) {
        let (w, h) = (self.0.width() as f64, self.0.height() as f64);
        let s = 155. / w.max(h);
        ctx.translate(96., 100. - p.rise);
        ctx.rotate(p.lean + p.ears * 0.25 + p.wave * 0.09);
        ctx.scale(s, s * (1. + p.stretch));
        ctx.translate(-w / 2., -h / 2.);
        image(ctx, &self.0);
    }
}
pub fn shadow(ctx: &Context, rise: f64) {
    let _ = ctx.save();
    ctx.translate(96., 175.);
    ctx.scale(50. - rise * 0.45, 7.);
    ctx.arc(0., 0., 1., 0., TAU);
    ctx.set_source_rgba(0.1, 0.06, 0.15, 0.16);
    let _ = ctx.fill();
    let _ = ctx.restore();
}
#[test]
fn rig_loads() {
    let rig = Bunny::new(192).expect("GTK SVG loader");
    assert_eq!(rig.0.len(), 9);
    assert!(rig
        .0
        .iter()
        .all(|layer| layer.has_alpha() && layer.width() == 192));
}

pub fn bow(ctx: &Context, p: Pose) {
    head(ctx, p);
    ctx.set_source_rgb(0.88, 0.32, 0.52);
    for x in [109., 131.] {
        ctx.move_to(120., 60.);
        ctx.curve_to(x, 44., x, 51., x, 60.);
        ctx.curve_to(x, 71., x, 72., 120., 60.);
        let _ = ctx.fill();
    }
    ctx.set_source_rgb(1., 0.72, 0.82);
    ctx.arc(120., 60., 4., 0., TAU);
    let _ = ctx.fill();
}

#[test]
fn right_peek_keeps_ears_above_eyes() {
    use gtk::cairo::{Format, ImageSurface};
    let surface = ImageSurface::create(Format::ARgb32, 192, 192).unwrap();
    let ctx = Context::new(&surface).unwrap();
    peek(&ctx, "Kanan");
    for (x, y) in [(77., 92.), (115., 92.)] {
        let eye = ctx.user_to_device(x, y);
        let ear = ctx.user_to_device(x, 22.);
        assert!(eye.0 > 0. && ear.1 > 0.);
        assert!(eye.1 - ear.1 > (eye.0 - ear.0).abs());
    }
    assert!(ctx.user_to_device(41., 150.).0 < 0.);
}

#[test]
fn rounded_edge_only_fills_the_two_corners() {
    use gtk::cairo::{Format, ImageSurface};
    let surface = ImageSurface::create(Format::ARgb32, 60, 30).unwrap();
    let ctx = Context::new(&surface).unwrap();
    ctx.translate(60., 0.);
    clip_corners(&ctx, 30., 15.);
    assert!(ctx.in_clip(-3., 2.).unwrap());
    assert!(ctx.in_clip(-3., 28.).unwrap());
    assert!(!ctx.in_clip(-3., 15.).unwrap());
    assert!(!ctx.in_clip(-10., 6.).unwrap());
}
