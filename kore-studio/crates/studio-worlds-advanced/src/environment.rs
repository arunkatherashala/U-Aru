use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, Copy)]
pub struct SkyColor {
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub intensity: f32,
}

impl SkyColor {
    pub fn new(zenith: Vec3, horizon: Vec3, intensity: f32) -> Self {
        Self {
            zenith: zenith.clamp(Vec3::ZERO, Vec3::ONE),
            horizon: horizon.clamp(Vec3::ZERO, Vec3::ONE),
            intensity: intensity.clamp(0.0, 1.0),
        }
    }

    pub fn sample(&self, elevation: f32) -> Vec3 {
        let clamped = elevation.clamp(0.0, 1.0);
        self.zenith.lerp(self.horizon, 1.0 - clamped) * self.intensity
    }

    pub fn default_clear_day() -> Self {
        Self::new(Vec3::new(0.4, 0.6, 1.0), Vec3::new(0.8, 0.9, 1.0), 0.9)
    }

    pub fn default_sunset() -> Self {
        Self::new(Vec3::new(0.3, 0.1, 0.1), Vec3::new(1.0, 0.6, 0.2), 0.7)
    }

    pub fn default_night() -> Self {
        Self::new(Vec3::new(0.05, 0.05, 0.1), Vec3::new(0.1, 0.1, 0.15), 0.2)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Copy)]
pub struct Weather {
    pub cloud_coverage: f32,
    pub precipitation: f32,
    pub wind_direction: Vec3,
    pub wind_speed: f32,
    pub fog_density: f32,
    pub temperature: f32,
}

impl Weather {
    pub fn new(cloud_coverage: f32, precipitation: f32, wind_direction: Vec3, wind_speed: f32, fog_density: f32, temperature: f32) -> Self {
        Self {
            cloud_coverage: cloud_coverage.clamp(0.0, 1.0),
            precipitation: precipitation.clamp(0.0, 1.0),
            wind_direction: wind_direction.normalize_or_zero(),
            wind_speed: wind_speed.max(0.0),
            fog_density: fog_density.clamp(0.0, 1.0),
            temperature: temperature.clamp(-50.0, 50.0),
        }
    }

    pub fn get_wind_vector(&self) -> Vec3 {
        self.wind_direction * self.wind_speed
    }

    pub fn is_raining(&self) -> bool {
        self.precipitation > 0.01 && self.temperature > -5.0
    }

    pub fn is_snowing(&self) -> bool {
        self.precipitation > 0.01 && self.temperature <= -5.0
    }

    pub fn default_clear() -> Self {
        Self::new(0.1, 0.0, Vec3::new(1.0, 0.0, 0.0), 5.0, 0.0, 20.0)
    }

    pub fn default_rain() -> Self {
        Self::new(0.8, 0.7, Vec3::new(1.0, 0.0, 0.5).normalize(), 15.0, 0.3, 10.0)
    }

    pub fn default_storm() -> Self {
        Self::new(1.0, 1.0, Vec3::new(1.0, 0.0, 1.0).normalize(), 30.0, 0.6, 5.0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Copy)]
pub struct Atmosphere {
    pub rayleigh_coefficient: f32,
    pub mie_coefficient: f32,
    pub height_falloff: f32,
    pub fog_color: Vec3,
}

impl Atmosphere {
    pub fn new(rayleigh_coefficient: f32, mie_coefficient: f32, height_falloff: f32, fog_color: Vec3) -> Self {
        Self {
            rayleigh_coefficient: rayleigh_coefficient.max(0.0),
            mie_coefficient: mie_coefficient.max(0.0),
            height_falloff: height_falloff.clamp(0.1, 1.0),
            fog_color: fog_color.clamp(Vec3::ZERO, Vec3::ONE),
        }
    }

    pub fn calculate_fog_at_distance(&self, distance: f32) -> f32 {
        (-distance * distance / 1000000.0).exp()
    }

    pub fn default_earth() -> Self {
        Self::new(0.005, 0.004, 0.75, Vec3::new(0.75, 0.9, 1.0))
    }

    pub fn default_dense_fog() -> Self {
        Self::new(0.01, 0.008, 0.5, Vec3::new(0.8, 0.8, 0.9))
    }
}

pub struct EnvironmentSystem {
    sky: SkyColor,
    weather: Weather,
    atmosphere: Atmosphere,
    time_of_day: f32,
    day_cycle_enabled: bool,
}

impl EnvironmentSystem {
    pub fn new() -> Self {
        Self {
            sky: SkyColor::default_clear_day(),
            weather: Weather::default_clear(),
            atmosphere: Atmosphere::default_earth(),
            time_of_day: 0.5,
            day_cycle_enabled: true,
        }
    }

    pub fn update(&mut self, delta_time: f32) {
        if self.day_cycle_enabled {
            self.time_of_day = (self.time_of_day + delta_time / 86400.0) % 1.0;
        }
    }

    pub fn get_sky_color(&self, elevation: f32) -> Vec3 {
        let mut color = self.sky.sample(elevation);
        color *= 1.0 - (self.weather.cloud_coverage * 0.5);
        color
    }

    pub fn get_ambient_light(&self) -> f32 {
        (self.sky.intensity * (1.0 - self.weather.fog_density * 0.3)).clamp(0.0, 1.0)
    }

    pub fn get_time_of_day(&self) -> f32 {
        self.time_of_day
    }

    pub fn set_time_of_day(&mut self, time: f32) {
        self.time_of_day = time.clamp(0.0, 1.0);
    }

    pub fn enable_day_cycle(&mut self, enabled: bool) {
        self.day_cycle_enabled = enabled;
    }
}

impl Default for EnvironmentSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sky_color_new() {
        let sky = SkyColor::new(Vec3::new(0.4, 0.6, 1.0), Vec3::new(0.8, 0.9, 1.0), 0.9);
        assert!(sky.zenith.length() > 0.0);
    }

    #[test]
    fn test_sky_color_clamp() {
        let sky = SkyColor::new(Vec3::new(2.0, 2.0, 2.0), Vec3::new(-1.0, -1.0, -1.0), 2.0);
        assert!(sky.intensity <= 1.0 && sky.intensity >= 0.0);
    }

    #[test]
    fn test_sky_sample() {
        let sky = SkyColor::default_clear_day();
        let color = sky.sample(0.5);
        assert!(color.length() > 0.0);
    }

    #[test]
    fn test_sky_presets() {
        let clear = SkyColor::default_clear_day();
        let night = SkyColor::default_night();
        assert!(clear.intensity > night.intensity);
    }

    #[test]
    fn test_weather_new() {
        let weather = Weather::new(0.5, 0.3, Vec3::new(1.0, 0.0, 1.0), 10.0, 0.2, 15.0);
        assert_eq!(weather.cloud_coverage, 0.5);
        assert_eq!(weather.precipitation, 0.3);
    }

    #[test]
    fn test_weather_clamp() {
        let weather = Weather::new(2.0, -1.0, Vec3::ONE, -5.0, 1.5, 100.0);
        assert!(weather.cloud_coverage <= 1.0 && weather.cloud_coverage >= 0.0);
    }

    #[test]
    fn test_weather_rain() {
        let clear = Weather::default_clear();
        assert!(!clear.is_raining());
        let rain = Weather::default_rain();
        assert!(rain.is_raining());
    }

    #[test]
    fn test_weather_snow() {
        let snow = Weather::new(1.0, 0.8, Vec3::ONE, 20.0, 0.5, -10.0);
        assert!(snow.is_snowing());
        assert!(!snow.is_raining());
    }

    #[test]
    fn test_weather_wind() {
        let weather = Weather::new(0.0, 0.0, Vec3::new(1.0, 0.0, 0.0), 10.0, 0.0, 0.0);
        let wind = weather.get_wind_vector();
        assert!((wind.x - 10.0).abs() < 0.01);
    }

    #[test]
    fn test_weather_presets() {
        let clear = Weather::default_clear();
        let rain = Weather::default_rain();
        assert!(clear.cloud_coverage < rain.cloud_coverage);
    }

    #[test]
    fn test_atmosphere_new() {
        let atm = Atmosphere::new(0.005, 0.004, 0.75, Vec3::new(0.75, 0.9, 1.0));
        assert_eq!(atm.rayleigh_coefficient, 0.005);
    }

    #[test]
    fn test_atmosphere_fog() {
        let atm = Atmosphere::default_earth();
        let fog_0 = atm.calculate_fog_at_distance(0.0);
        let fog_100 = atm.calculate_fog_at_distance(100.0);
        assert!(fog_0 > fog_100);
    }

    #[test]
    fn test_atmosphere_presets() {
        let dense = Atmosphere::default_dense_fog();
        let earth = Atmosphere::default_earth();
        assert!(dense.mie_coefficient > earth.mie_coefficient);
    }

    #[test]
    fn test_environment_new() {
        let env = EnvironmentSystem::new();
        assert!(env.sky.intensity > 0.0);
        assert_eq!(env.time_of_day, 0.5);
    }

    #[test]
    fn test_environment_sky_color() {
        let env = EnvironmentSystem::new();
        let color = env.get_sky_color(0.5);
        assert!(color.x >= 0.0 && color.x <= 1.0);
    }

    #[test]
    fn test_environment_ambient_light() {
        let env = EnvironmentSystem::new();
        let light = env.get_ambient_light();
        assert!(light >= 0.0 && light <= 1.0);
    }

    #[test]
    fn test_environment_time_of_day() {
        let mut env = EnvironmentSystem::new();
        env.set_time_of_day(0.25);
        assert_eq!(env.get_time_of_day(), 0.25);
    }

    #[test]
    fn test_environment_update() {
        let mut env = EnvironmentSystem::new();
        let initial = env.get_time_of_day();
        env.update(1000.0);
        assert_ne!(initial, env.get_time_of_day());
    }

    #[test]
    fn test_environment_day_cycle() {
        let mut env = EnvironmentSystem::new();
        env.enable_day_cycle(true);
        env.update(43200.0);
        assert!(env.get_time_of_day() > 0.0);
    }

    #[test]
    fn test_environment_deterministic() {
        let mut env1 = EnvironmentSystem::new();
        let mut env2 = EnvironmentSystem::new();
        for _ in 0..100 {
            env1.update(100.0);
            env2.update(100.0);
        }
        assert!((env1.get_time_of_day() - env2.get_time_of_day()).abs() < 0.0001);
    }
}
