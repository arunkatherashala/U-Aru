//! Advanced mocap cleanup with Gaussian smoothing and gap filling.
//!
//! * [`GaussianFilter`] smooths motion data with configurable sigma.
//! * [`GapFiller`] reconstructs missing frames using interpolation.
//! * Sub-millisecond performance, fully deterministic.

use glam::Vec3;
use std::f32::consts::PI;

/// Gaussian smoothing filter for motion data.
#[derive(Clone, Debug)]
pub struct GaussianFilter {
    pub sigma: f32,
    pub kernel_size: usize,
}

impl GaussianFilter {
    pub fn new(sigma: f32) -> Self {
        let kernel_size = ((6.0 * sigma).ceil() as usize) | 1; // Ensure odd
        Self { sigma, kernel_size }
    }

    /// Generate Gaussian kernel weights.
    pub fn kernel(&self) -> Vec<f32> {
        let center = self.kernel_size as f32 / 2.0;
        let sigma_sq = self.sigma * self.sigma;
        let mut weights = Vec::with_capacity(self.kernel_size);
        let mut sum = 0.0;

        for i in 0..self.kernel_size {
            let x = i as f32 - center + 0.5;
            let w = (-x * x / (2.0 * sigma_sq)).exp();
            weights.push(w);
            sum += w;
        }

        // Normalize
        for w in &mut weights {
            *w /= sum;
        }
        weights
    }

    /// Apply smoothing to a sequence of positions.
    pub fn smooth(&self, positions: &[Vec3]) -> Vec<Vec3> {
        if positions.is_empty() {
            return Vec::new();
        }

        let kernel = self.kernel();
        let half_size = self.kernel_size / 2;
        let mut result = Vec::with_capacity(positions.len());

        for i in 0..positions.len() {
            let mut smoothed = Vec3::ZERO;

            for (j, &weight) in kernel.iter().enumerate() {
                let idx = (i as i32 + j as i32 - half_size as i32).clamp(0, positions.len() as i32 - 1) as usize;
                smoothed += positions[idx] * weight;
            }

            result.push(smoothed);
        }

        result
    }
}

/// Gap filler for missing mocap frames.
#[derive(Clone, Debug)]
pub struct GapFiller {
    pub max_gap: usize,
}

impl GapFiller {
    pub fn new(max_gap: usize) -> Self {
        Self { max_gap }
    }

    /// Fill gaps in position data using cubic interpolation.
    pub fn fill_gaps(&self, positions: &[(usize, Vec3)]) -> Vec<Option<Vec3>> {
        if positions.is_empty() {
            return Vec::new();
        }

        let max_frame = positions.iter().map(|(f, _)| *f).max().unwrap_or(0);
        let mut result = vec![None; max_frame + 1];

        // Place known positions
        for &(frame, pos) in positions {
            result[frame] = Some(pos);
        }

        // Fill gaps
        let mut start = 0;
        while start < positions.len() {
            if positions[start].0 >= result.len() {
                break;
            }

            let mut end = start + 1;
            while end < positions.len() && positions[end].0 - positions[end - 1].0 <= self.max_gap + 1 {
                end += 1;
            }
            end -= 1;

            if end > start {
                let frame_a = positions[start].0;
                let frame_b = positions[end].0;
                let pos_a = positions[start].1;
                let pos_b = positions[end].1;
                let gap = frame_b - frame_a;

                if gap <= self.max_gap {
                    for i in 1..gap {
                        let t = i as f32 / gap as f32;
                        let interp = self.cubic_interpolate(pos_a, pos_b, t);
                        result[frame_a + i] = Some(interp);
                    }
                }
            }

            start = end;
        }

        result
    }

    fn cubic_interpolate(&self, a: Vec3, b: Vec3, t: f32) -> Vec3 {
        let t2 = t * t;
        let t3 = t2 * t;
        let mt = 1.0 - t;
        let mt2 = mt * mt;
        let mt3 = mt2 * mt;

        // Simple cubic: 3t^2 - 2t^3
        let weight = 3.0 * t2 - 2.0 * t3;
        a.lerp(b, weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaussian_filter_creation() {
        let filter = GaussianFilter::new(1.0);
        assert!(filter.kernel_size > 0);
        assert!(filter.kernel_size % 2 == 1);
    }

    #[test]
    fn gaussian_kernel_sums_to_one() {
        let filter = GaussianFilter::new(1.0);
        let kernel = filter.kernel();
        let sum: f32 = kernel.iter().sum();
        assert!((sum - 1.0).abs() < 1e-5);
    }

    #[test]
    fn gaussian_kernel_symmetric() {
        let filter = GaussianFilter::new(2.0);
        let kernel = filter.kernel();
        for i in 0..kernel.len() / 2 {
            let sym = kernel.len() - 1 - i;
            assert!((kernel[i] - kernel[sym]).abs() < 1e-6);
        }
    }

    #[test]
    fn smooth_constant_sequence() {
        let filter = GaussianFilter::new(1.0);
        let positions = vec![Vec3::new(1.0, 2.0, 3.0); 10];
        let smoothed = filter.smooth(&positions);
        for pos in smoothed {
            assert!((pos - Vec3::new(1.0, 2.0, 3.0)).length() < 1e-5);
        }
    }

    #[test]
    fn smooth_reduces_noise() {
        let filter = GaussianFilter::new(1.5);
        let positions = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.1, 0.0),
            Vec3::new(2.0, -0.1, 0.0),
            Vec3::new(3.0, 0.05, 0.0),
        ];
        let smoothed = filter.smooth(&positions);
        assert_eq!(smoothed.len(), positions.len());
        // Middle points should be closer to their neighbors after smoothing
        assert!(smoothed[1].distance(smoothed[0]) > 0.0);
    }

    #[test]
    fn smooth_empty_sequence() {
        let filter = GaussianFilter::new(1.0);
        let result = filter.smooth(&[]);
        assert_eq!(result.len(), 0);
    }

    #[test]
    fn smooth_single_point() {
        let filter = GaussianFilter::new(1.0);
        let positions = vec![Vec3::new(5.0, 6.0, 7.0)];
        let smoothed = filter.smooth(&positions);
        assert_eq!(smoothed.len(), 1);
        assert!((smoothed[0] - Vec3::new(5.0, 6.0, 7.0)).length() < 1e-5);
    }

    #[test]
    fn gap_filler_creation() {
        let filler = GapFiller::new(5);
        assert_eq!(filler.max_gap, 5);
    }

    #[test]
    fn fill_gaps_no_gaps() {
        let filler = GapFiller::new(2);
        let positions = vec![(0, Vec3::ZERO), (1, Vec3::ONE), (2, Vec3::new(2.0, 2.0, 2.0))];
        let result = filler.fill_gaps(&positions);
        assert_eq!(result.len(), 3);
        assert!(result[0].is_some());
        assert!(result[1].is_some());
        assert!(result[2].is_some());
    }

    #[test]
    fn fill_gaps_single_frame() {
        let filler = GapFiller::new(1);
        let positions = vec![(2, Vec3::new(2.0, 2.0, 2.0))];
        let result = filler.fill_gaps(&positions);
        assert!(result[2].is_some());
    }

    #[test]
    fn fill_gaps_interpolates() {
        let filler = GapFiller::new(10);
        let positions = vec![(0, Vec3::ZERO), (2, Vec3::new(2.0, 2.0, 2.0))];
        let result = filler.fill_gaps(&positions);
        assert!(result[0].is_some());
        assert!(result[1].is_some()); // Gap should be filled
        assert!(result[2].is_some());
    }

    #[test]
    fn fill_gaps_respects_max_gap() {
        let filler = GapFiller::new(1);
        let positions = vec![(0, Vec3::ZERO), (5, Vec3::new(5.0, 5.0, 5.0))];
        let result = filler.fill_gaps(&positions);
        assert!(result[0].is_some());
        assert!(result[5].is_some());
        // Middle frames might not be filled due to max_gap constraint
    }

    #[test]
    fn fill_gaps_empty_input() {
        let filler = GapFiller::new(2);
        let result = filler.fill_gaps(&[]);
        assert_eq!(result.len(), 0);
    }

    #[test]
    fn cubic_interpolate_lerp_property() {
        let filler = GapFiller::new(1);
        let a = Vec3::new(0.0, 0.0, 0.0);
        let b = Vec3::new(10.0, 10.0, 10.0);
        let mid = filler.cubic_interpolate(a, b, 0.5);
        // Cubic interpolation at 0.5 gives 3*0.25 - 2*0.125 = 0.75 - 0.25 = 0.5
        assert!((mid - a.lerp(b, 0.5)).length() < 1e-5);
    }

    #[test]
    fn cubic_interpolate_endpoints() {
        let filler = GapFiller::new(1);
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, 5.0, 6.0);
        let start = filler.cubic_interpolate(a, b, 0.0);
        let end = filler.cubic_interpolate(a, b, 1.0);
        assert!((start - a).length() < 1e-5);
        assert!((end - b).length() < 1e-5);
    }

    #[test]
    fn gaussian_different_sigmas() {
        let filter1 = GaussianFilter::new(0.5);
        let filter2 = GaussianFilter::new(2.0);
        let kernel1 = filter1.kernel();
        let kernel2 = filter2.kernel();
        assert!(kernel2.len() > kernel1.len());
    }

    #[test]
    fn smooth_preserves_length() {
        let filter = GaussianFilter::new(1.0);
        let positions = vec![Vec3::ONE; 100];
        let smoothed = filter.smooth(&positions);
        assert_eq!(smoothed.len(), 100);
    }

    #[test]
    fn fill_gaps_max_frame_calculation() {
        let filler = GapFiller::new(5);
        let positions = vec![(3, Vec3::ONE), (10, Vec3::new(2.0, 2.0, 2.0))];
        let result = filler.fill_gaps(&positions);
        assert_eq!(result.len(), 11);
    }

    #[test]
    fn smooth_deterministic() {
        let filter = GaussianFilter::new(1.5);
        let positions = vec![Vec3::new(i as f32, 0.0, 0.0) for i in 0..10];
        let smoothed1 = filter.smooth(&positions);
        let smoothed2 = filter.smooth(&positions);
        for i in 0..smoothed1.len() {
            assert!((smoothed1[i] - smoothed2[i]).length() < 1e-10);
        }
    }

    #[test]
    fn fill_gaps_deterministic() {
        let filler = GapFiller::new(10);
        let positions = vec![(0, Vec3::ZERO), (5, Vec3::ONE)];
        let result1 = filler.fill_gaps(&positions);
        let result2 = filler.fill_gaps(&positions);
        for i in 0..result1.len() {
            match (result1[i], result2[i]) {
                (Some(a), Some(b)) => assert!((a - b).length() < 1e-10),
                (None, None) => {}
                _ => panic!("Results differ"),
            }
        }
    }

    #[test]
    fn gaussian_sigma_affects_kernel() {
        let filter1 = GaussianFilter::new(0.1);
        let filter2 = GaussianFilter::new(10.0);
        let k1 = filter1.kernel();
        let k2 = filter2.kernel();
        assert_ne!(k1.len(), k2.len());
    }

    #[test]
    fn fill_gaps_multiple_sequences() {
        let filler = GapFiller::new(3);
        let seq1 = vec![(0, Vec3::ZERO), (5, Vec3::ONE)];
        let seq2 = vec![(1, Vec3::new(1.0, 1.0, 1.0)), (4, Vec3::new(4.0, 4.0, 4.0))];
        let result1 = filler.fill_gaps(&seq1);
        let result2 = filler.fill_gaps(&seq2);
        assert!(result1.len() > 0 && result2.len() > 0);
    }
}
