use super::rig::Pose;
use crate::config::Config;
use std::f64::consts::{PI, TAU};

pub const DANCE_MS: u64 = 32;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum State {
    Greeting,
    Celebrate,
    Idle,
    Hover,
    Jump,
    Music,
    Low,
    Charging,
    Asleep,
}

// Rising bass edges drive one bounce each. The clock stays independent of
// the user's animation speed, including during fast or slow playback.
#[derive(Default)]
pub struct Rhythm {
    previous: f64,
    last: Option<f64>,
    strength: f64,
    left: bool,
}
impl Rhythm {
    pub fn sample(&mut self, level: f64, now: f64) {
        let edge = level - self.previous;
        self.previous = level;
        if level >= 0.16 && edge >= 0.085 && self.last.is_none_or(|t| now - t >= 0.18) {
            self.last = Some(now);
            self.strength = (0.48 + edge * 1.4).min(1.);
            self.left = !self.left;
        }
    }
    fn pulse(&self, now: f64) -> (f64, f64) {
        let Some(last) = self.last else {
            return (0., 0.);
        };
        let age = (now - last).max(0.);
        let hit = self.strength * (1. - age / 0.32).max(0.).powi(2);
        let sway = (1. - age / 0.55).max(0.) * if self.left { -1. } else { 1. };
        (hit, sway)
    }
}

#[derive(Default)]
pub struct Inputs {
    pub hover: bool,
    pub pointer: f64,
    pub rhythm: Rhythm,
    pub seconds: f64,
    pub music: bool,
    pub charging: bool,
    pub low: bool,
    pub inactive: f64,
    pub jump_age: Option<f64>,
    pub startup: bool,
    pub celebration: Option<f64>,
}
impl Inputs {
    pub fn state(&self, c: &Config, t: f64) -> State {
        let on = |k: &str| c.0[k] == true;
        if on("jump") && self.jump_age.is_some_and(|a| a < 0.58) {
            State::Jump
        } else if self.celebration.is_some_and(|t| t < 1.2) {
            State::Celebrate
        } else if on("hover")
            && self.hover
            && (self.music || !on("sleep") || self.inactive < c.n("sleep_seconds") as f64)
        {
            State::Hover
        } else if on("greet") && self.startup && t < 1.45 {
            State::Greeting
        } else if on("sleep") && !self.music && self.inactive >= c.n("sleep_seconds") as f64 {
            State::Asleep
        } else if self.charging && on("charge") {
            State::Charging
        } else if self.low && on("low") {
            State::Low
        } else if self.music && on("dance") {
            State::Music
        } else {
            State::Idle
        }
    }
    pub fn target(&self, c: &Config, t: f64, moving: bool) -> (Pose, u64) {
        let state = self.state(c, t);
        let mut p = Pose::default();
        let mut delay = 160;
        if moving && c.0["breath"] == true {
            p.stretch = 0.023 * (t * 1.9).sin();
        }
        let mut happy = false;
        let mut sleepy = false;
        match state {
            State::Celebrate => {
                let x = self.celebration.unwrap_or_default() / 1.2;
                let pulse = (TAU * x).sin().abs();
                p.wave = pulse * 1.8;
                p.rise = pulse * 10.;
                p.lean = (TAU * x).sin() * 0.1;
                happy = true;
                delay = 30;
            }
            State::Greeting => {
                let env = (PI * t / 1.45).sin();
                p.wave = env * (1.9 + 0.6 * (t * 16.).sin());
                p.ears = env * 0.19;
                p.lean = env * 0.08;
                happy = true;
                delay = 33;
            }
            State::Hover => {
                p.ears = 0.36;
                p.lean = self.pointer * 0.13;
                p.stretch += 0.025;
                delay = 50;
            }
            State::Jump => {
                let x = self.jump_age.unwrap_or(0.) / 0.58;
                p.rise = 4. * x * (1. - x) * 15.;
                p.stretch = 0.02 * (TAU * x).sin();
                p.ears = 0.50 * (PI * x).sin();
                happy = true;
                delay = 25;
            }
            State::Music => {
                happy = true;
            }
            State::Charging => {
                happy = true;
                p.ears = 0.1 + 0.08 * (t * 2.).sin();
            }
            State::Low => {
                sleepy = true;
                p.ears = 0.58;
                p.lean = -0.1;
            }
            State::Asleep => {
                sleepy = true;
                p.ears = 0.8;
                p.lean = 0.13;
                let breath = if c.0["breath"] == true && c.s("profile") != "Power Saver" {
                    (t * 1.65).sin()
                } else {
                    0.
                };
                p.stretch = -0.06 + 0.018 * breath;
                p.rise = -9. + 2.5 * breath;
                p.ears += 0.045 * breath;
                delay = 220;
            }
            State::Idle => {}
        }
        if matches!(
            state,
            State::Charging | State::Low | State::Music | State::Hover
        ) && self.music
            && c.0["dance"] == true
        {
            let (hit, sway) = self.rhythm.pulse(self.seconds);
            p.lean += 0.20 * sway + 0.045 * (t * 3.).sin();
            p.rise = 15. * hit;
            p.stretch += 0.042 * hit;
            p.ears += 0.12 + 0.42 * hit;
            p.wave = 0.22 + 0.75 * hit;
            delay = DANCE_MS;
        }
        match c.s("expression") {
            "Ceria" => p.smile = 1.,
            "Mengantuk" => p.eyes = 1.,
            "Lembut" => {}
            _ if sleepy => p.eyes = 1.,
            _ if happy => p.smile = 1.,
            _ => {}
        }
        let period = c.n("mascot_frequency") as f64;
        let phase = t % period - period + 0.32;
        if moving && c.0["blink"] == true && p.smile == 0. && p.eyes == 0. && phase > 0. {
            p.eyes = (phase * PI / 0.32).sin();
            delay = 26;
        }
        let intensity = c.n("mascot_intensity") as f64 / 100.;
        p.lean *= intensity;
        p.wave *= intensity;
        p.rise *= intensity;
        p.stretch *= intensity;
        p.ears *= intensity;
        if !moving {
            p.rise = 0.;
            p.stretch = 0.;
            p.wave = 0.;
            p.lean = 0.;
            p.ears = 0.;
        }
        (p, delay)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priority_and_pause() {
        let c = Config::parse("{}");
        let mut i = Inputs {
            startup: true,
            ..Inputs::default()
        };
        assert_eq!(i.state(&c, 0.), State::Greeting);
        i.music = true;
        assert_eq!(i.state(&c, 3.), State::Music);
        let quiet = i.target(&c, 3., true).0;
        i.rhythm.sample(1., 0.);
        assert!(i.target(&c, 3., true).0.rise > quiet.rise);
        i.music = false;
        assert_eq!(i.state(&c, 4.), State::Idle);
        i.low = true;
        assert_eq!(i.state(&c, 5.), State::Low);
        i.charging = true;
        assert_eq!(i.state(&c, 6.), State::Charging);
        i.inactive = 300.;
        assert_eq!(i.state(&c, 7.), State::Asleep);
        i.hover = true;
        assert_eq!(i.state(&c, 8.), State::Asleep);
        i.inactive = 0.;
        assert_eq!(i.state(&c, 8.), State::Hover);
        i.jump_age = Some(0.2);
        assert_eq!(i.state(&c, 9.), State::Jump);
        i.jump_age = Some(0.8);
        assert_eq!(i.state(&c, 10.), State::Hover);
    }
    #[test]
    fn bass_edges_alternate_and_decay() {
        let mut r = Rhythm::default();
        r.sample(0.04, 0.);
        assert_eq!(r.pulse(0.), (0., 0.));
        r.sample(0.8, 0.1);
        let (hit, side) = r.pulse(0.1);
        assert!(hit > 0. && side < 0.);
        r.sample(0.3, 0.15);
        r.sample(0.9, 0.2);
        assert!(r.pulse(0.2).0 < hit && r.pulse(0.2).1 < 0.);
        r.sample(0.9, 0.7);
        assert_eq!(r.pulse(0.7), (0., 0.));
        r.sample(0.2, 0.8);
        r.sample(0.7, 0.9);
        assert!(r.pulse(0.9).1 > 0.);
    }

    #[test]
    fn sleep_breathes_until_playback() {
        let c = Config::parse("{}");
        let mut i = Inputs {
            inactive: 20.,
            ..Default::default()
        };
        let p = i.target(&c, 1., true).0;
        assert_eq!(p.eyes, 1.);
        assert!(p.rise < 0. && p.rise != i.target(&c, 2., true).0.rise);
        assert_eq!(i.target(&c, 1., false).0.rise, 0.);
        i.music = true;
        assert_eq!(i.state(&c, 2.), State::Music);
        i.rhythm.sample(0.9, 0.);
        assert!(i.target(&c, 2., true).0.rise > 10.);
    }

    #[test]
    fn switches() {
        let c = Config::parse(r#"{"dance":false,"hover":false,"jump":false}"#);
        let i = Inputs {
            music: true,
            hover: true,
            jump_age: Some(0.2),
            ..Inputs::default()
        };
        assert_eq!(i.state(&c, 5.), State::Idle);
        let (p, _) = i.target(&c, 2., false);
        assert_eq!(p.stretch, 0.);
    }
}
