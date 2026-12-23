use super::rig::Pose;
use crate::config::Config;
use std::f64::consts::{PI, TAU};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum State {
    Greeting,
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
    pub music: bool,
    pub charging: bool,
    pub low: bool,
    pub inactive: f64,
    pub jump_age: Option<f64>,
    pub startup: bool,
}
impl Inputs {
    pub fn state(&self, c: &Config, t: f64) -> State {
        let on = |k: &str| c.0[k] == true;
        if on("jump") && self.jump_age.is_some_and(|a| a < 0.58) {
            State::Jump
        } else if on("hover") && self.hover {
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
                p.lean = 0.10 * (t * 5.).sin();
                p.rise = 3.5 * (1. - (t * 10.).cos());
                p.ears = 0.12 * (t * 10.).sin();
                delay = 50;
            }
            State::Charging => {
                happy = true;
                p.ears = 0.1;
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
        if matches!(state, State::Charging | State::Low) && self.music && c.0["dance"] == true {
            p.lean += 0.07 * (t * 5.).sin();
            p.rise = 3. * (1. - (t * 10.).cos());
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
        let phase = t % 4.8;
        if moving && c.0["blink"] == true && p.smile == 0. && p.eyes == 0. && phase > 4.48 {
            p.eyes = ((phase - 4.48) * PI / 0.32).sin();
            delay = 26;
        }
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
        i.music = false;
        assert_eq!(i.state(&c, 4.), State::Idle);
        i.low = true;
        assert_eq!(i.state(&c, 5.), State::Low);
        i.charging = true;
        assert_eq!(i.state(&c, 6.), State::Charging);
        i.inactive = 300.;
        assert_eq!(i.state(&c, 7.), State::Asleep);
        i.hover = true;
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
