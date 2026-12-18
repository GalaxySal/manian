use crate::math::{lerp, smoothstep};
use crate::noise::Rng;
use crate::render::Environment;

/// Game minutes that pass per real second.
pub const GAME_MINUTES_PER_SECOND: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameClock {
    /// Minutes since day 0, 00:00.
    pub minutes: f64,
    pub rate: f32,
}

impl GameClock {
    pub fn new(day: u32, hour: f32) -> GameClock {
        GameClock { minutes: f64::from(day) * 1440.0 + f64::from(hour) * 60.0, rate: GAME_MINUTES_PER_SECOND }
    }

    pub fn advance(&mut self, real_seconds: f32) {
        self.minutes += f64::from(real_seconds * self.rate);
    }

    pub fn hours(&self) -> f32 {
        (self.minutes.rem_euclid(1440.0) / 60.0) as f32
    }

    pub fn day(&self) -> u32 {
        (self.minutes / 1440.0).max(0.0) as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherKind {
    Clear,
    Hazy,
    Overcast,
    Rain,
    Fog,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Params {
    overcast: f32,
    rain: f32,
    fog: f32,
    wind: f32,
}

impl WeatherKind {
    fn params(self) -> Params {
        match self {
            WeatherKind::Clear => Params { overcast: 0.05, rain: 0.0, fog: 0.0, wind: 0.25 },
            WeatherKind::Hazy => Params { overcast: 0.25, rain: 0.0, fog: 0.25, wind: 0.15 },
            WeatherKind::Overcast => Params { overcast: 0.75, rain: 0.0, fog: 0.08, wind: 0.5 },
            WeatherKind::Rain => Params { overcast: 0.95, rain: 0.85, fog: 0.2, wind: 0.7 },
            WeatherKind::Fog => Params { overcast: 0.5, rain: 0.0, fog: 0.85, wind: 0.05 },
        }
    }

    /// Possible next states with weights; rain and fog only come from cloudier states.
    fn next(self) -> &'static [(WeatherKind, f32)] {
        use WeatherKind as W;
        match self {
            W::Clear => &[(W::Clear, 3.0), (W::Hazy, 2.0), (W::Overcast, 1.0), (W::Fog, 0.4)],
            W::Hazy => &[(W::Clear, 2.0), (W::Hazy, 1.0), (W::Overcast, 1.5), (W::Fog, 0.6)],
            W::Overcast => &[(W::Clear, 1.0), (W::Hazy, 1.0), (W::Overcast, 1.0), (W::Rain, 1.6)],
            W::Rain => &[(W::Overcast, 2.0), (W::Rain, 1.0), (W::Fog, 0.4)],
            W::Fog => &[(W::Hazy, 2.0), (W::Clear, 1.0), (W::Overcast, 0.6)],
        }
    }
}

/// Weather state machine: holds a state for a while (game minutes), then blends to the next.
#[derive(Clone, Debug)]
pub struct Weather {
    pub current: WeatherKind,
    pub target: WeatherKind,
    /// 0..1 progress of the blend from `current` to `target`.
    pub blend: f32,
    hold: f32,
    rng: Rng,
    pub wind_dir: f32,
}

const BLEND_MINUTES: f32 = 25.0;

impl Weather {
    pub fn new(seed: u64, start: WeatherKind) -> Weather {
        let mut rng = Rng::new(seed ^ 0x5745_4154);
        let hold = rng.range(90.0, 300.0);
        let wind_dir = rng.range(0.0, std::f32::consts::TAU);
        Weather { current: start, target: start, blend: 1.0, hold, rng, wind_dir }
    }

    /// Advances by game minutes.
    pub fn advance(&mut self, minutes: f32) {
        if self.blend < 1.0 {
            self.blend = (self.blend + minutes / BLEND_MINUTES).min(1.0);
            if self.blend >= 1.0 {
                self.current = self.target;
            }
            return;
        }
        self.hold -= minutes;
        self.wind_dir += self.rng.range(-0.002, 0.002) * minutes;
        if self.hold > 0.0 {
            return;
        }
        let opts = self.current.next();
        let total: f32 = opts.iter().map(|o| o.1).sum();
        let mut pick = self.rng.range(0.0, total);
        let mut next = self.current;
        for (k, w) in opts {
            if pick < *w {
                next = *k;
                break;
            }
            pick -= w;
        }
        self.hold = match next {
            WeatherKind::Rain | WeatherKind::Fog => self.rng.range(40.0, 150.0),
            _ => self.rng.range(90.0, 360.0),
        };
        if next != self.current {
            self.target = next;
            self.blend = 0.0;
        }
    }

    pub fn force(&mut self, kind: WeatherKind) {
        self.current = kind;
        self.target = kind;
        self.blend = 1.0;
    }

    pub fn environment(&self, hours: f32) -> Environment {
        let a = self.current.params();
        let b = self.target.params();
        let t = smoothstep(0.0, 1.0, self.blend);
        let rain_t = if self.target == WeatherKind::Rain { smoothstep(0.5, 1.0, self.blend) } else { smoothstep(0.0, 0.5, self.blend) };
        Environment {
            time_of_day_hours: hours,
            overcast: lerp(a.overcast, b.overcast, t),
            rain: lerp(a.rain, b.rain, rain_t),
            fog: lerp(a.fog, b.fog, t),
            wind: lerp(a.wind, b.wind, t),
            wind_dir: self.wind_dir,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_wraps_days() {
        let mut c = GameClock::new(0, 23.5);
        c.advance(60.0);
        assert!((c.hours() - 0.5).abs() < 1e-3 && c.day() == 1);
    }

    #[test]
    fn weather_is_deterministic_and_varied() {
        let mut a = Weather::new(7, WeatherKind::Clear);
        let mut b = Weather::new(7, WeatherKind::Clear);
        let mut seen = Vec::new();
        for _ in 0..20000 {
            a.advance(1.0);
            b.advance(1.0);
            assert_eq!(a.target, b.target);
            if !seen.contains(&a.target) {
                seen.push(a.target);
            }
            let e = a.environment(12.0);
            assert!((0.0..=1.0).contains(&e.rain) && (0.0..=1.0).contains(&e.overcast));
        }
        assert!(seen.len() >= 4, "{seen:?}");
    }
}
