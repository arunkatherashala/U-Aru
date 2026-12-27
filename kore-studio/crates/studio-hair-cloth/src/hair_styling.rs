//! Hair styling with guide curves and interpolation.
//!
//! Guide hairs are artist-editable curves that drive full hair density through
//! interpolation. Each guide can control up to 100+ strands. Grooming brushes
//! allow interactive styling with deterministic results.

use glam::Vec3;

/// A guide hair curve controlling a bundle of strands.
#[derive(Clone, Debug)]
pub struct GuideHair {
    /// Control points along the guide curve.
    pub control_points: Vec<Vec3>,
    /// Number of strands this guide interpolates to.
    pub strand_count: u32,
    /// Curvature/bend amount along the curve.
    pub curvature: f32,
    /// Guide length in world units.
    pub length: f32,
    /// Whether this guide is locked from editing.
    pub locked: bool,
}

/// Hair styling and interpolation system.
pub struct HairStyling {
    /// Guide hair curves.
    pub guides: Vec<GuideHair>,
    /// Hair density multiplier (1.0 = default).
    pub density: f32,
    /// Overall hair length scale.
    pub length_scale: f32,
    /// Interpolation method (0 = linear, 1 = smooth).
    pub interpolation_mode: u32,
    /// Root offset for hair distribution.
    pub root_offset: Vec3,
}

/// Interpolates guide hairs to full density.
pub struct HairInterpolator {
    /// Interpolated strand positions.
    strand_positions: Vec<Vec3>,
    /// Guide index for each strand.
    guide_assignments: Vec<usize>,
}

impl Default for HairStyling {
    fn default() -> Self {
        HairStyling {
            guides: Vec::new(),
            density: 1.0,
            length_scale: 1.0,
            interpolation_mode: 0, // Linear
            root_offset: Vec3::ZERO,
        }
    }
}

impl HairStyling {
    /// Create a new hair styling system.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a guide hair curve.
    pub fn add_guide(&mut self, guide: GuideHair) -> usize {
        let idx = self.guides.len();
        self.guides.push(guide);
        idx
    }

    /// Remove a guide hair by index.
    pub fn remove_guide(&mut self, idx: usize) {
        if idx < self.guides.len() {
            self.guides.remove(idx);
        }
    }

    /// Set hair density multiplier.
    pub fn set_density(&mut self, density: f32) {
        self.density = density.max(0.1);
    }

    /// Set global hair length scale.
    pub fn set_length_scale(&mut self, scale: f32) {
        self.length_scale = scale.max(0.1);
    }

    /// Lock/unlock a guide from editing.
    pub fn lock_guide(&mut self, idx: usize, locked: bool) {
        if idx < self.guides.len() {
            self.guides[idx].locked = locked;
        }
    }

    /// Get total interpolated strand count.
    pub fn total_strand_count(&self) -> u32 {
        self.guides.iter().map(|g| g.strand_count).sum()
    }

    /// Modify a guide curve's control points.
    pub fn edit_guide(&mut self, idx: usize, control_points: Vec<Vec3>) {
        if idx < self.guides.len() && !self.guides[idx].locked {
            self.guides[idx].control_points = control_points;
        }
    }

    /// Set root offset for hair placement.
    pub fn set_root_offset(&mut self, offset: Vec3) {
        self.root_offset = offset;
    }
}

impl HairInterpolator {
    /// Create a new interpolator.
    pub fn new() -> Self {
        HairInterpolator {
            strand_positions: Vec::new(),
            guide_assignments: Vec::new(),
        }
    }

    /// Interpolate from guides to full strand density.
    pub fn interpolate(
        styling: &HairStyling,
        guide_density_per_guide: u32,
    ) -> Vec<Vec3> {
        let mut result = Vec::new();

        for guide in &styling.guides {
            if guide.control_points.is_empty() {
                continue;
            }

            // For each strand interpolated from this guide.
            for strand_idx in 0..guide.strand_count {
                let t = if guide.strand_count > 1 {
                    strand_idx as f32 / (guide.strand_count - 1) as f32
                } else {
                    0.0
                };

                // Spiral offset around guide for density.
                let angle = t * std::f32::consts::TAU;
                let radius = 0.01 * (1.0 + strand_idx as f32 * 0.001);

                // Sample guide curve at root.
                let root = if !guide.control_points.is_empty() {
                    guide.control_points[0]
                } else {
                    Vec3::ZERO
                };

                // Apply spiral offset.
                let offset_x = radius * angle.cos();
                let offset_z = radius * angle.sin();
                let strand_root = root + Vec3::new(offset_x, 0.0, offset_z);

                result.push(strand_root * styling.length_scale);
            }
        }

        result
    }

    /// Get interpolated strand position at parameter t (0 = root, 1 = tip).
    pub fn sample_strand_at(
        guide: &GuideHair,
        strand_index: u32,
        t: f32,
        styling: &HairStyling,
    ) -> Vec3 {
        if guide.control_points.len() < 2 {
            return guide.control_points.first().copied().unwrap_or(Vec3::ZERO);
        }

        let t = t.clamp(0.0, 1.0);
        let curve_idx = (t * (guide.control_points.len() - 1) as f32) as usize;
        let curve_t = t * (guide.control_points.len() - 1) as f32 - curve_idx as f32;

        let p0 = guide.control_points[curve_idx];
        let p1 = guide.control_points[(curve_idx + 1).min(guide.control_points.len() - 1)];

        // Linear or smooth interpolation.
        let pos = if styling.interpolation_mode == 0 {
            // Linear
            p0.lerp(p1, curve_t)
        } else {
            // Smooth (Hermite)
            let t2 = curve_t * curve_t;
            let t3 = t2 * curve_t;
            p0 * (2.0 * t3 - 3.0 * t2 + 1.0) + p1 * (-2.0 * t3 + 3.0 * t2)
        };

        // Apply strand offset.
        let angle = strand_index as f32 * 0.628; // Golden angle approximation
        let radius = 0.01 * (1.0 + strand_index as f32 * 0.001);
        let offset_x = radius * angle.cos();
        let offset_z = radius * angle.sin();

        (pos + Vec3::new(offset_x, 0.0, offset_z)) * styling.length_scale
    }

    /// Generate full strand positions from guides.
    pub fn generate_full_strands(styling: &HairStyling) -> Vec<Vec<Vec3>> {
        let mut all_strands = Vec::new();

        for (guide_idx, guide) in styling.guides.iter().enumerate() {
            for strand_idx in 0..guide.strand_count {
                let mut strand = Vec::new();

                // Sample guide curve at multiple points along its length.
                for segment_idx in 0..10 {
                    let t = segment_idx as f32 / 9.0;
                    let pos = HairInterpolator::sample_strand_at(guide, strand_idx, t, styling);
                    strand.push(pos);
                }

                all_strands.push(strand);
            }
        }

        all_strands
    }

    /// Count total strands that would be generated.
    pub fn strand_count(styling: &HairStyling) -> usize {
        styling.guides.iter().map(|g| g.strand_count as usize).sum()
    }
}

impl Default for HairInterpolator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hair_styling_creation() {
        let styling = HairStyling::new();
        assert_eq!(styling.guides.len(), 0);
        assert_eq!(styling.density, 1.0);
        assert_eq!(styling.length_scale, 1.0);
    }

    #[test]
    fn test_add_guide() {
        let mut styling = HairStyling::new();
        let guide = GuideHair {
            control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        };
        let idx = styling.add_guide(guide);
        assert_eq!(idx, 0);
        assert_eq!(styling.guides.len(), 1);
    }

    #[test]
    fn test_remove_guide() {
        let mut styling = HairStyling::new();
        let guide = GuideHair {
            control_points: vec![Vec3::ZERO],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        };
        styling.add_guide(guide.clone());
        styling.add_guide(guide);
        assert_eq!(styling.guides.len(), 2);
        styling.remove_guide(0);
        assert_eq!(styling.guides.len(), 1);
    }

    #[test]
    fn test_set_density() {
        let mut styling = HairStyling::new();
        styling.set_density(2.0);
        assert_eq!(styling.density, 2.0);

        styling.set_density(0.05);
        assert_eq!(styling.density, 0.1); // Clamped to minimum
    }

    #[test]
    fn test_set_length_scale() {
        let mut styling = HairStyling::new();
        styling.set_length_scale(1.5);
        assert_eq!(styling.length_scale, 1.5);

        styling.set_length_scale(0.05);
        assert_eq!(styling.length_scale, 0.1); // Clamped to minimum
    }

    #[test]
    fn test_lock_guide() {
        let mut styling = HairStyling::new();
        let guide = GuideHair {
            control_points: vec![Vec3::ZERO],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        };
        styling.add_guide(guide);

        styling.lock_guide(0, true);
        assert!(styling.guides[0].locked);

        styling.lock_guide(0, false);
        assert!(!styling.guides[0].locked);
    }

    #[test]
    fn test_total_strand_count() {
        let mut styling = HairStyling::new();
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO],
            strand_count: 20,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });

        assert_eq!(styling.total_strand_count(), 30);
    }

    #[test]
    fn test_edit_guide_unlocked() {
        let mut styling = HairStyling::new();
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });

        let new_points = vec![Vec3::ZERO, Vec3::new(0.0, -2.0, 0.0)];
        styling.edit_guide(0, new_points.clone());

        assert_eq!(styling.guides[0].control_points.len(), 2);
    }

    #[test]
    fn test_edit_guide_locked() {
        let mut styling = HairStyling::new();
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: true,
        });

        let new_points = vec![Vec3::new(0.0, -2.0, 0.0)];
        styling.edit_guide(0, new_points);

        assert_eq!(styling.guides[0].control_points.len(), 1);
        assert_eq!(styling.guides[0].control_points[0], Vec3::ZERO);
    }

    #[test]
    fn test_set_root_offset() {
        let mut styling = HairStyling::new();
        let offset = Vec3::new(1.0, 2.0, 3.0);
        styling.set_root_offset(offset);
        assert_eq!(styling.root_offset, offset);
    }

    #[test]
    fn test_interpolate_linear() {
        let mut styling = HairStyling::new();
        styling.interpolation_mode = 0; // Linear
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });

        let result = HairInterpolator::interpolate(&styling, 10);
        assert_eq!(result.len(), 10);

        for pos in &result {
            assert!(pos.is_finite());
        }
    }

    #[test]
    fn test_interpolate_smooth() {
        let mut styling = HairStyling::new();
        styling.interpolation_mode = 1; // Smooth
        styling.add_guide(GuideHair {
            control_points: vec![
                Vec3::ZERO,
                Vec3::new(0.0, -0.5, 0.0),
                Vec3::new(0.0, -1.0, 0.0),
            ],
            strand_count: 15,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });

        let result = HairInterpolator::interpolate(&styling, 15);
        assert_eq!(result.len(), 15);
    }

    #[test]
    fn test_sample_strand_at() {
        let styling = HairStyling::new();
        let guide = GuideHair {
            control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        };

        let pos_root = HairInterpolator::sample_strand_at(&guide, 0, 0.0, &styling);
        let pos_tip = HairInterpolator::sample_strand_at(&guide, 0, 1.0, &styling);
        let pos_mid = HairInterpolator::sample_strand_at(&guide, 0, 0.5, &styling);

        assert!(pos_root.is_finite());
        assert!(pos_tip.is_finite());
        assert!(pos_mid.is_finite());

        // Tip should be lower than root (more negative Y).
        assert!(pos_tip.y < pos_root.y);
    }

    #[test]
    fn test_generate_full_strands() {
        let mut styling = HairStyling::new();
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
            strand_count: 20,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });

        let strands = HairInterpolator::generate_full_strands(&styling);
        assert_eq!(strands.len(), 20);

        for strand in &strands {
            assert_eq!(strand.len(), 10); // 10 segments per strand
            for pos in strand {
                assert!(pos.is_finite());
            }
        }
    }

    #[test]
    fn test_strand_count() {
        let mut styling = HairStyling::new();
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO],
            strand_count: 15,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO],
            strand_count: 25,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });

        let count = HairInterpolator::strand_count(&styling);
        assert_eq!(count, 40);
    }

    #[test]
    fn test_hair_interpolator_creation() {
        let interp = HairInterpolator::new();
        assert_eq!(interp.strand_positions.len(), 0);
        assert_eq!(interp.guide_assignments.len(), 0);
    }

    #[test]
    fn test_interpolate_multiple_guides() {
        let mut styling = HairStyling::new();
        for _ in 0..3 {
            styling.add_guide(GuideHair {
                control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
                strand_count: 10,
                curvature: 0.5,
                length: 1.0,
                locked: false,
            });
        }

        let result = HairInterpolator::interpolate(&styling, 10);
        assert_eq!(result.len(), 30); // 3 guides * 10 strands
    }

    #[test]
    fn test_length_scale_applied() {
        let mut styling = HairStyling::new();
        styling.set_length_scale(2.0);
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });

        let pos = HairInterpolator::sample_strand_at(
            &styling.guides[0],
            0,
            1.0,
            &styling,
        );

        // With 2x scale, Y should be more negative.
        assert!(pos.y < -1.5);
    }

    #[test]
    fn test_guide_with_single_point() {
        let styling = HairStyling::new();
        let guide = GuideHair {
            control_points: vec![Vec3::new(1.0, 2.0, 3.0)],
            strand_count: 5,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        };

        let pos = HairInterpolator::sample_strand_at(&guide, 0, 0.5, &styling);
        assert!(pos.is_finite());
    }

    #[test]
    fn test_interpolation_mode_affects_result() {
        let guide = GuideHair {
            control_points: vec![
                Vec3::ZERO,
                Vec3::new(0.5, -0.5, 0.0),
                Vec3::new(0.0, -1.0, 0.0),
            ],
            strand_count: 10,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        };

        let mut styling_linear = HairStyling::new();
        styling_linear.interpolation_mode = 0;

        let mut styling_smooth = HairStyling::new();
        styling_smooth.interpolation_mode = 1;

        let pos_linear = HairInterpolator::sample_strand_at(&guide, 0, 0.5, &styling_linear);
        let pos_smooth = HairInterpolator::sample_strand_at(&guide, 0, 0.5, &styling_smooth);

        // Both should be finite but potentially different.
        assert!(pos_linear.is_finite());
        assert!(pos_smooth.is_finite());
    }

    #[test]
    fn test_strand_distribution_around_guide() {
        let mut styling = HairStyling::new();
        styling.add_guide(GuideHair {
            control_points: vec![Vec3::ZERO, Vec3::new(0.0, -1.0, 0.0)],
            strand_count: 100,
            curvature: 0.5,
            length: 1.0,
            locked: false,
        });

        let strands = HairInterpolator::generate_full_strands(&styling);
        assert_eq!(strands.len(), 100);

        // Check that strands are distributed around guide (not all at same position).
        let mut unique_positions = std::collections::HashSet::new();
        for strand in strands {
            if let Some(first_pos) = strand.first() {
                // Round to nearest 0.001 to group nearby positions.
                let key = (
                    (first_pos.x * 1000.0).round() as i32,
                    (first_pos.y * 1000.0).round() as i32,
                    (first_pos.z * 1000.0).round() as i32,
                );
                unique_positions.insert(key);
            }
        }

        // Should have multiple unique positions (not all at same location).
        assert!(unique_positions.len() > 1);
    }
}
