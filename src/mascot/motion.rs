use super::rig::Pose;
use crate::config::Config;
use std::f64::consts::{PI, TAU};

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

#[derive(Default)]
pub struct Inputs {
    pub hover: bool,
    pub pointer: f64,
    pub bass: f64,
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
                p.stretch = -0.065;
                delay = 350;
            }
            State::Idle => {}
        }
        if matches!(
            state,
            State::Charging | State::Low | State::Music | State::Hover
        ) && self.music
            && c.0["dance"] == true
        {
            let beat = self.bass.powi(3);
            p.lean += (0.09 + beat * 0.08) * (t * 5.).sin();
            p.rise = 2. * (1. - (t * 10.).cos()) + 10. * beat;
            p.ears += 0.26 * beat;
            p.wave = 0.55 + 0.45 * (t * 5.).sin();
            delay = 50;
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
        i.bass = 1.;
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
