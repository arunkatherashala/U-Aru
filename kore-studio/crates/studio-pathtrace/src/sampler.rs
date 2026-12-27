//! Sampling utilities for path tracing

use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;
use glam::Vec3;

/// Random number generator for path tracing
pub struct Sampler {
    rng: StdRng,
}

impl Sampler {
    /// Create a new sampler with optional seed
    pub fn new(seed: Option<u64>) -> Self {
        let rng = match seed {
            Some(s) => StdRng::seed_from_u64(s),
            None => StdRng::from_entropy(),
        };
        Self { rng }
    }

    /// Get next random float [0, 1)
    pub fn next_f32(&mut self) -> f32 {
        self.rng.gen::<f32>()
    }

    /// Get next random float in range [a, b)
    pub fn next_f32_range(&mut self, a: f32, b: f32) -> f32 {
        self.rng.gen_range(a..b)
    }

    /// Sample a point on a unit hemisphere
    pub fn hemisphere(&mut self) -> Vec3 {
        let u1 = self.next_f32();
        let u2 = self.next_f32();

        let r = u1.sqrt();
        let theta = 2.0 * std::f32::consts::PI * u2;

        Vec3::new(
            r * theta.cos(),
            r * theta.sin(),
            (1.0 - u1).sqrt(),
        )
    }

    /// Sample a cosine-weighted hemisphere
    pub fn cosine_hemisphere(&mut self) -> Vec3 {
        let u1 = self.next_f32();
        let u2 = self.next_f32();

        let r = u1.sqrt();
        let theta = 2.0 * std::f32::consts::PI * u2;

        Vec3::new(
            r * theta.cos(),
            r * theta.sin(),
            (1.0 - u1).sqrt(),
        )
    }

    /// Sample a point in a unit disk
    pub fn disk(&mut self) -> (f32, f32) {
        let u1 = self.next_f32();
        let u2 = self.next_f32();

        let r = u1.sqrt();
        let theta = 2.0 * std::f32::consts::PI * u2;

        (r * theta.cos(), r * theta.sin())
    }

    /// Sample a point on a unit sphere
    pub fn sphere(&mut self) -> Vec3 {
        let u1 = self.next_f32();
        let u2 = self.next_f32();

        let theta = 2.0 * std::f32::consts::PI * u1;
        let phi = (2.0 * u2 - 1.0).acos();

        Vec3::new(
            phi.sin() * theta.cos(),
            phi.sin() * theta.sin(),
            phi.cos(),
        )
    }

    /// Box-Muller transform for Gaussian samples
    pub fn gaussian(&mut self) -> f32 {
        let u1 = self.next_f32().max(1e-6);
        let u2 = self.next_f32();

        let r = (-2.0 * u1.ln()).sqrt();
        let theta = 2.0 * std::f32::consts::PI * u2;

        r * theta.cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sampler_creation() {
        let _sampler = Sampler::new(Some(42));
    }

    #[test]
    fn test_next_f32() {
        let mut sampler = Sampler::new(Some(42));
        let v = sampler.next_f32();
        assert!(v >= 0.0 && v < 1.0);
    }

    #[test]
    fn test_next_f32_range() {
        let mut sampler = Sampler::new(Some(42));
        let v = sampler.next_f32_range(5.0, 10.0);
        assert!(v >= 5.0 && v < 10.0);
    }

    #[test]
    fn test_hemisphere() {
        let mut sampler = Sampler::new(Some(42));
        let p = sampler.hemisphere();
        let len = p.length();
        assert!((len - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_disk() {
        let mut sampler = Sampler::new(Some(42));
        let (x, y) = sampler.disk();
        let r = (x * x + y * y).sqrt();
        assert!(r >= 0.0 && r <= 1.0);
    }

    #[test]
    fn test_sphere() {
        let mut sampler = Sampler::new(Some(42));
        let p = sampler.sphere();
        let len = p.length();
        assert!((len - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_gaussian() {
        let mut sampler = Sampler::new(Some(42));
        let v = sampler.gaussian();
        assert!(v.is_finite());
    }

    #[test]
    fn test_deterministic() {
        let mut s1 = Sampler::new(Some(42));
        let v1 = s1.next_f32();

        let mut s2 = Sampler::new(Some(42));
        let v2 = s2.next_f32();

        assert_eq!(v1, v2);
    }
}
