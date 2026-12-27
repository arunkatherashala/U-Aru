//! Bokeh and optical effects
use glam::Vec3;
use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BokehShape {
    Circle,
    Polygon(u32),
    Custom,
}

pub struct DepthOfFieldEffect {
    pub enabled: bool,
    pub focus_distance: f32,
    pub f_number: f32,
}

impl Default for DepthOfFieldEffect {
    fn default() -> Self {
        DepthOfFieldEffect {
            enabled: true,
            focus_distance: 10.0,
            f_number: 2.8,
        }
    }
}

impl DepthOfFieldEffect {
    pub fn new(focus_distance: f32, f_number: f32) -> Result<Self> {
        if focus_distance <= 0.0 {
            return Err(crate::LightingError::InvalidFocalLength(focus_distance));
        }
        Ok(DepthOfFieldEffect {
            enabled: true,
            focus_distance,
            f_number,
        })
    }
}

pub struct BokehEffect {
    pub dof: DepthOfFieldEffect,
}

impl Default for BokehEffect {
    fn default() -> Self {
        BokehEffect {
            dof: DepthOfFieldEffect::default(),
        }
    }
}

impl BokehEffect {
    pub fn new() -> Self {
        BokehEffect::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dof_creation() {
        let dof = DepthOfFieldEffect::new(10.0, 2.8).unwrap();
        assert_eq!(dof.focus_distance, 10.0);
    }

    #[test]
    fn test_bokeh_effect() {
        let effect = BokehEffect::new();
        assert!(effect.dof.enabled);
    }
}
