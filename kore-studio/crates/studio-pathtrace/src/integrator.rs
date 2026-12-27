//! Path integrator for progressive rendering

use glam::Vec3;
use crate::aov::AovBuffer;

/// A render target containing multiple AOVs
pub struct RenderTarget {
    pub width: u32,
    pub height: u32,
    pub aovs: Vec<AovBuffer>,
    pub sample_number: u32,
}

impl RenderTarget {
    /// Create a new render target
    pub fn new(width: u32, height: u32) -> crate::Result<Self> {
        if width == 0 || height == 0 {
            return Err(crate::PathTraceError::InvalidResolution(
                "width and height must be > 0".to_string(),
            ));
        }

        Ok(Self {
            width,
            height,
            aovs: Vec::new(),
            sample_number: 0,
        })
    }

    /// Add an AOV to this render target
    pub fn add_aov(&mut self, aov: AovBuffer) -> crate::Result<()> {
        if aov.width != self.width || aov.height != self.height {
            return Err(crate::PathTraceError::InvalidResolution(
                format!(
                    "AOV size {}x{} doesn't match target {}x{}",
                    aov.width, aov.height, self.width, self.height
                ),
            ));
        }

        self.aovs.push(aov);
        Ok(())
    }

    /// Get AOV by name
    pub fn get_aov_mut(&mut self, name: &str) -> Option<&mut AovBuffer> {
        self.aovs.iter_mut().find(|aov| aov.aov_type.name() == name)
    }

    /// Increment sample counter
    pub fn next_sample(&mut self) {
        self.sample_number += 1;
    }

    /// Get total sample count
    pub fn sample_count(&self) -> u32 {
        self.sample_number
    }
}

/// A path integrator for rendering
pub struct PathIntegrator {
    pub max_bounce: u32,
    pub russian_roulette_threshold: u32,
}

impl Default for PathIntegrator {
    fn default() -> Self {
        Self {
            max_bounce: 8,
            russian_roulette_threshold: 3,
        }
    }
}

impl PathIntegrator {
    /// Create a new path integrator
    pub fn new(max_bounce: u32) -> Self {
        Self {
            max_bounce,
            ..Default::default()
        }
    }

    /// Trace a primary ray and return radiance
    pub fn trace(&self, _x: u32, _y: u32) -> Vec3 {
        // Placeholder implementation
        // In a real GPU implementation, this would be dispatched to WGPU
        Vec3::new(0.5, 0.5, 0.5)
    }

    /// Set Russian roulette threshold (bounces after which to apply)
    pub fn set_russian_roulette_threshold(&mut self, threshold: u32) {
        self.russian_roulette_threshold = threshold;
    }

    /// Get maximum bounce count
    pub fn max_bounces(&self) -> u32 {
        self.max_bounce
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aov::AovType;

    #[test]
    fn test_render_target_creation() {
        let target = RenderTarget::new(1920, 1080).unwrap();
        assert_eq!(target.width, 1920);
        assert_eq!(target.height, 1080);
        assert_eq!(target.aovs.len(), 0);
    }

    #[test]
    fn test_render_target_invalid_resolution() {
        let result = RenderTarget::new(0, 1080);
        assert!(result.is_err());
    }

    #[test]
    fn test_add_aov_to_target() {
        let mut target = RenderTarget::new(1920, 1080).unwrap();
        let aov = AovBuffer::new(AovType::Beauty, 1920, 1080);

        let result = target.add_aov(aov);
        assert!(result.is_ok());
        assert_eq!(target.aovs.len(), 1);
    }

    #[test]
    fn test_add_mismatched_aov() {
        let mut target = RenderTarget::new(1920, 1080).unwrap();
        let aov = AovBuffer::new(AovType::Beauty, 1024, 768);

        let result = target.add_aov(aov);
        assert!(result.is_err());
    }

    #[test]
    fn test_get_aov_mut() {
        let mut target = RenderTarget::new(1920, 1080).unwrap();
        let aov = AovBuffer::new(AovType::Beauty, 1920, 1080);
        target.add_aov(aov).unwrap();

        let retrieved = target.get_aov_mut("beauty");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_sample_counter() {
        let mut target = RenderTarget::new(1920, 1080).unwrap();
        assert_eq!(target.sample_count(), 0);

        target.next_sample();
        assert_eq!(target.sample_count(), 1);

        target.next_sample();
        assert_eq!(target.sample_count(), 2);
    }

    #[test]
    fn test_path_integrator_creation() {
        let integrator = PathIntegrator::default();
        assert_eq!(integrator.max_bounce, 8);
        assert_eq!(integrator.russian_roulette_threshold, 3);
    }

    #[test]
    fn test_path_integrator_custom() {
        let integrator = PathIntegrator::new(16);
        assert_eq!(integrator.max_bounce, 16);
    }

    #[test]
    fn test_path_integrator_trace() {
        let integrator = PathIntegrator::default();
        let color = integrator.trace(0, 0);
        assert!(color.is_finite());
    }
}
