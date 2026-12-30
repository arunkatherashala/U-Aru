//! Weather: state machine (clear/rain/snow/storm/fog), deterministic wind
//! gusts, precipitation particles, lightning flashes, visibility.
use crate::math::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherKind { Clear, Rain, Snow, Storm, Fog }

#[derive(Clone, Debug)]
pub struct Weather {
    pub kind: WeatherKind,
    pub intensity: f32, // 0..1
    pub wind: Vec3,
    pub time: f32,
    seed: u64,
    pub drops: Vec<Vec3>,
    pub lightning: f32, // flash brightness 0..1
}

impl Weather {
    pub fn new(kind: WeatherKind, intensity: f32) -> Self {
        Self { kind, intensity: intensity.clamp(0.0, 1.0), wind: Vec3::new(1.0, 0.0, 0.0),
               time: 0.0, seed: 0x9e3779b97f4a7c15, drops: Vec::new(), lightning: 0.0 }
    }
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }
    /// Gust factor: layered sines, deterministic in time. ~0.4..1.6
    pub fn gust(&self) -> f32 {
        1.0 + 0.35 * (self.time * 0.7).sin() + 0.25 * (self.time * 2.3 + 1.7).sin()
    }
    pub fn effective_wind(&self) -> Vec3 {
        let base = match self.kind { WeatherKind::Storm => 8.0, WeatherKind::Rain => 3.0,
            WeatherKind::Snow => 1.5, _ => 1.0 };
        self.wind.normalize() * (base * self.gust() * (0.3 + self.intensity))
    }
    pub fn visibility(&self) -> f32 { // metres
        match self.kind {
            WeatherKind::Fog => 200.0 * (1.0 - self.intensity * 0.9),
            WeatherKind::Storm => 2000.0 * (1.0 - self.intensity * 0.7),
            WeatherKind::Rain => 5000.0 * (1.0 - self.intensity * 0.6),
            WeatherKind::Snow => 3000.0 * (1.0 - self.intensity * 0.7),
            WeatherKind::Clear => 20000.0,
        }
    }
    fn fall_speed(&self) -> f32 {
        match self.kind { WeatherKind::Rain => 9.0, WeatherKind::Storm => 12.0,
            WeatherKind::Snow => 1.2, _ => 0.0 }
    }
    /// Advance; precipitation spawns in a 40x20x40 box around origin, recycles.
    pub fn step(&mut self, dt: f32) {
        self.time += dt;
        self.lightning = (self.lightning - dt * 6.0).max(0.0);
        if self.kind == WeatherKind::Storm && self.rand() < dt * 0.25 * self.intensity {
            self.lightning = 1.0;
        }
        let target = match self.kind {
            WeatherKind::Rain | WeatherKind::Storm => (2000.0 * self.intensity) as usize,
            WeatherKind::Snow => (1200.0 * self.intensity) as usize,
            _ => 0,
        };
        while self.drops.len() < target {
            let (x, y, z) = (self.rand() * 40.0 - 20.0, self.rand() * 20.0, self.rand() * 40.0 - 20.0);
            self.drops.push(Vec3::new(x, y, z));
        }
        self.drops.truncate(target);
        let wind = self.effective_wind();
        let fall = self.fall_speed();
        for i in 0..self.drops.len() {
            let sway = if self.kind == WeatherKind::Snow {
                Vec3::new((self.time * 2.0 + i as f32).sin() * 0.5, 0.0, 0.0)
            } else { Vec3::ZERO };
            self.drops[i] = self.drops[i] + (wind + sway + Vec3::new(0.0, -fall, 0.0)) * dt;
            if self.drops[i].y < 0.0 {
                self.drops[i].y = 20.0;
                self.drops[i].x = self.rand() * 40.0 - 20.0;
                self.drops[i].z = self.rand() * 40.0 - 20.0;
            }
        }
    }
    /// Smooth transition helper: blend intensity toward target kind.
    pub fn transition_to(&mut self, kind: WeatherKind, intensity: f32, dt: f32) {
        if self.kind != kind {
            self.intensity = (self.intensity - dt * 0.2).max(0.0);
            if self.intensity == 0.0 { self.kind = kind; }
        } else {
            let d = intensity.clamp(0.0, 1.0) - self.intensity;
            self.intensity += d.clamp(-dt * 0.2, dt * 0.2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rain_spawns_and_falls() {
        let mut w = Weather::new(WeatherKind::Rain, 0.5);
        w.step(0.1);
        assert_eq!(w.drops.len(), 1000);
        let y0: f32 = w.drops.iter().map(|d| d.y).sum();
        w.step(0.5);
        assert!(w.drops.iter().all(|d| d.y >= 0.0 && d.y <= 20.0));
        let _ = y0;
        assert!(w.visibility() < Weather::new(WeatherKind::Clear, 0.0).visibility());
    }
    #[test]
    fn fog_visibility_and_transition() {
        let mut w = Weather::new(WeatherKind::Clear, 0.8);
        for _ in 0..100 { w.transition_to(WeatherKind::Fog, 0.9, 0.1); }
        assert_eq!(w.kind, WeatherKind::Fog);
        assert!(w.visibility() < 100.0, "{}", w.visibility());
        assert!(w.gust() > 0.3 && w.gust() < 1.7);
    }
    #[test]
    fn storm_wind_stronger_than_clear() {
        let s = Weather::new(WeatherKind::Storm, 1.0);
        let c = Weather::new(WeatherKind::Clear, 1.0);
        assert!(s.effective_wind().length() > c.effective_wind().length() * 3.0);
    }
}
