//! PCM from the default output monitor only. No recording or microphone fallback.
use gtk::{glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    io::{self, Read},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};
const N: usize = 512;
const BANDS: usize = 32;
type Frame = [f32; BANDS];

// Radix-2 FFT of a Hann-windowed 42.7 ms frame at 12 kHz.
fn spectrum(bytes: &[u8; N * 2]) -> Frame {
    use std::f32::consts::TAU;
    let mut x = [(0f32, 0f32); N];
    for (i, s) in bytes.chunks_exact(2).enumerate() {
        let sample = i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.;
        let rev = i.reverse_bits() >> (usize::BITS - N.trailing_zeros());
        x[rev].0 = sample * (0.5 - 0.5 * (TAU * i as f32 / N as f32).cos());
    }
    let mut step = 2;
    while step <= N {
        let (sin, cos) = (-TAU / step as f32).sin_cos();
        for group in x.chunks_exact_mut(step) {
            let (mut a, mut b) = (1., 0.);
            for k in 0..step / 2 {
                let (re, im) = group[k + step / 2];
                let (p, q) = (re * a - im * b, re * b + im * a);
                let (u, v) = group[k];
                group[k] = (u + p, v + q);
                group[k + step / 2] = (u - p, v - q);
                (a, b) = (a * cos - b * sin, a * sin + b * cos);
            }
        }
        step *= 2;
    }
    // Narrow bands for bass, wider bands at high frequencies.
    let mut lo = 1;
    std::array::from_fn(|i| {
        let hi = (1
            + ((N / 2 - 1) as f32)
                .powf((i + 1) as f32 / BANDS as f32)
                .round() as usize)
            .max(lo + 1)
            .min(N / 2);
        let power = x[lo..hi].iter().map(|(a, b)| a * a + b * b).sum::<f32>();
        // Emphasize bass and vocal presence without changing output audio.
        let gain = match lo {
            2..=8 => 1.6,
            9..=135 => 2.0,
            _ => 1.0,
        };
        lo = hi;
        ((power.sqrt() * gain * (4. / N as f32)).max(0.0001).log10() / 2.6 + 1.).clamp(0., 1.)
    })
}
#[derive(Default)]
struct Stream {
    child: Option<Child>,
    levels: Frame,
    stop: bool,
    ended: bool,
}
fn listen(shared: &Mutex<Stream>) -> io::Result<()> {
    let mut child = Command::new("parec")
        .args([
            "--device=@DEFAULT_MONITOR@",
            "--client-name=Lunette",
            "--raw",
            "--format=s16le",
            "--channels=1",
            "--rate=12000",
            "--latency-msec=50",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut output = child.stdout.take().unwrap();
    {
        let mut s = shared.lock().unwrap();
        if s.stop {
            drop(s);
            let _ = child.kill();
            let _ = child.wait();
            return Ok(());
        }
        s.child = Some(child);
    }
    let mut input = [0; N * 2];
    while output.read_exact(&mut input).is_ok() {
        let frame = spectrum(&input);
        let mut s = shared.lock().unwrap();
        if s.stop {
            break;
        }
        for (level, v) in s.levels.iter_mut().zip(frame) {
            *level = (*level * 0.68).max(v);
        }
    }
    let child = shared.lock().unwrap().child.take();
    if let Some(mut child) = child {
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok(())
}
struct Capture {
    shared: Arc<Mutex<Stream>>,
    timer: Option<glib::SourceId>,
}
impl Drop for Capture {
    fn drop(&mut self) {
        if let Some(id) = self.timer.take() {
            id.remove();
        }
        let mut s = self.shared.lock().unwrap();
        s.stop = true;
        if let Some(c) = s.child.as_mut() {
            let _ = c.kill();
        }
    }
}
// Send only seven quantized levels to Cinnamon, never audio samples.
fn panel_bands(frame: Frame) -> Vec<u8> {
    (0..7)
        .map(|i| {
            let peak = frame[i * BANDS / 7..(i + 1) * BANDS / 7]
                .iter()
                .copied()
                .fold(0f32, f32::max);
            (peak * 20.).round() as u8
        })
        .collect()
}
pub struct Meter {
    mascot: Option<std::rc::Weak<crate::mascot::Mascot>>,
    panel: RefCell<Option<gtk::gio::SimpleAction>>,
    pub small: gtk::DrawingArea,
    pub large: gtk::DrawingArea,
    playing: Cell<bool>,
    frame: Cell<Frame>,
    run: RefCell<Option<Capture>>,
    interval: u64,
    retry: RefCell<Option<glib::SourceId>>,
}
impl Drop for Meter {
    fn drop(&mut self) {
        if let Some(id) = self.retry.take() {
            id.remove();
        }
    }
}
impl Meter {
    pub fn new(
        c: &crate::config::Config,
        mascot: Option<std::rc::Weak<crate::mascot::Mascot>>,
    ) -> Rc<Self> {
        let meter = Rc::new(Self {
            mascot,
            panel: RefCell::default(),
            small: gtk::DrawingArea::new(),
            large: gtk::DrawingArea::new(),
            playing: Cell::new(false),
            frame: Cell::new([0.; BANDS]),
            run: RefCell::default(),
            interval: if c.s("profile") == "Power Saver" {
                100
            } else {
                43
            },
            retry: RefCell::default(),
        });
        let a = c.s("accent").parse::<gtk::gdk::RGBA>().unwrap();
        let b = c.s("secondary").parse::<gtk::gdk::RGBA>().unwrap();
        for (area, mini) in [(&meter.small, true), (&meter.large, false)] {
            area.set_size_request(if mini { 36 } else { 96 }, if mini { 18 } else { 26 });
            area.set_valign(gtk::Align::Center);
            area.set_widget_name("spectrum");
            let weak = Rc::downgrade(&meter);
            area.connect_map(move |_| {
                if let Some(s) = weak.upgrade() {
                    s.sync()
                }
            });
            let weak = Rc::downgrade(&meter);
            area.connect_unmap(move |_| {
                let w = weak.clone();
                glib::idle_add_local_once(move || {
                    if let Some(s) = w.upgrade() {
                        s.sync()
                    }
                });
            });
            let weak = Rc::downgrade(&meter);
            area.connect_draw(move |area, ctx| {
                let Some(m) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                let frame = m.frame.get();
                let bars = if mini { 9 } else { BANDS };
                let w = area.allocated_width() as f64;
                let h = area.allocated_height() as f64;
                let pitch = w / bars as f64;
                let thick = (pitch * 0.67).clamp(1., 5.);
                let gradient = gtk::cairo::LinearGradient::new(0., 0., w, 0.);
                gradient.add_color_stop_rgb(0., a.red(), a.green(), a.blue());
                gradient.add_color_stop_rgb(1., b.red(), b.green(), b.blue());
                let _ = ctx.set_source(&gradient);
                ctx.set_line_cap(gtk::cairo::LineCap::Round);
                for i in 0..bars {
                    let value = frame[i * BANDS / bars..(i + 1) * BANDS / bars]
                        .iter()
                        .copied()
                        .fold(0f32, f32::max) as f64;
                    let x = (i as f64 + 0.5) * pitch;
                    let height = value * (h - thick) * 0.5;
                    ctx.set_line_width(if value < 0.02 { 1.7 } else { thick });
                    ctx.move_to(x, h * 0.5 - height);
                    ctx.line_to(x, h * 0.5 + height + 0.05);
                    let _ = ctx.stroke();
                }
                glib::Propagation::Proceed
            });
        }
        meter
    }
    pub fn playing(self: &Rc<Self>, playing: bool) {
        self.playing.set(playing);
        self.sync();
    }
    pub fn set_panel(self: &Rc<Self>, action: Option<gtk::gio::SimpleAction>) {
        self.panel.replace(action);
        self.publish(self.frame.get());
        self.sync();
    }
    fn publish(&self, frame: Frame) {
        if let Some(a) = self.panel.borrow().as_ref() {
            let levels = panel_bands(frame).to_variant();
            if a.state().as_ref() != Some(&levels) {
                a.set_state(&levels);
            }
        }
    }
    fn display(&self, frame: Frame) {
        if self.frame.replace(frame) != frame {
            if let Some(m) = self.mascot.as_ref().and_then(|w| w.upgrade()) {
                let bass = frame[1..8].iter().copied().fold(0f32, f32::max);
                m.bass(bass as f64);
            }
            self.publish(frame);
            for area in [&self.small, &self.large] {
                if area.is_mapped() {
                    area.queue_draw();
                }
            }
        }
    }
    fn sync(self: &Rc<Self>) {
        if !self.playing.get()
            || !(self.panel.borrow().is_some() || self.small.is_mapped() || self.large.is_mapped())
        {
            if let Some(id) = self.retry.take() {
                id.remove();
            }
            self.run.take();
            self.display([0.; BANDS]);
            return;
        }
        if self.retry.borrow().is_some() || self.run.borrow().is_some() {
            return;
        }
        let shared = Arc::new(Mutex::new(Stream::default()));
        let state = shared.clone();
        std::thread::spawn(move || {
            let _ = listen(&state);
            state.lock().unwrap().ended = true;
        });
        self.large.set_tooltip_text(Some("Spektrum keluaran audio"));
        let weak = Rc::downgrade(self);
        let state = shared.clone();
        let id = glib::timeout_add_local(Duration::from_millis(self.interval), move || {
            let Some(m) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let (ended, frame) = {
                let s = state.lock().unwrap();
                (s.ended, s.levels)
            };
            if ended {
                m.display([0.; BANDS]);
                m.large
                    .set_tooltip_text(Some("Audio tidak tersedia · periksa parec"));
                if let Some(r) = m.run.borrow_mut().as_mut() {
                    r.timer.take();
                }
                m.run.take();
                let weak = Rc::downgrade(&m);
                m.retry.replace(Some(glib::timeout_add_local_once(
                    Duration::from_secs(10),
                    move || {
                        if let Some(m) = weak.upgrade() {
                            m.retry.take();
                            m.sync();
                        }
                    },
                )));
                return glib::ControlFlow::Break;
            }
            m.display(frame);
            glib::ControlFlow::Continue
        });
        self.run.replace(Some(Capture {
            shared,
            timer: Some(id),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seven_panel_bands() {
        let mut frame = [0.; BANDS];
        assert_eq!(panel_bands(frame), vec![0; 7]);
        frame[0] = 1.;
        frame[31] = 0.5;
        assert_eq!(panel_bands(frame), vec![20, 0, 0, 0, 0, 0, 10]);
    }
    #[test]
    fn silent() {
        assert_eq!(spectrum(&[0; N * 2]), [0.; BANDS]);
    }
    #[test]
    fn pitch() {
        let peak = |freq: f32| {
            let mut input = [0; N * 2];
            for (i, pair) in input.chunks_exact_mut(2).enumerate() {
                let v = (16000. * (std::f32::consts::TAU * freq * i as f32 / 12000.).sin()) as i16;
                pair.copy_from_slice(&v.to_le_bytes());
            }
            let frame = spectrum(&input);
            let (i, level) = frame
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap();
            assert!(*level > 0.7);
            i
        };
        assert!(peak(100.) < 8);
        assert!((8..29).contains(&peak(800.)));
        assert!(peak(800.) < peak(3800.));
    }
}
