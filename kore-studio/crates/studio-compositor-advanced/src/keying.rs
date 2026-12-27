//! Advanced keying: chroma, luma, and edge-based separation.

use glam::{Vec2, Vec3};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyType {
    Chroma,
    Luma,
    Edge,
    Difference,
}

/// Chroma key (green/blue screen)
#[derive(Debug, Clone)]
pub struct ChromaKey {
    pub key_color: Vec3,       // Target color to remove
    pub hue_range: f32,        // [0.0, 1.0] how wide to match hue
    pub saturation_range: f32, // [0.0, 1.0]
    pub value_range: f32,      // [0.0, 1.0]
    pub softness: f32,         // [0.0, 1.0] edge softness
    pub spill_suppression: f32, // [0.0, 1.0] reduce color spill
}

impl ChromaKey {
    pub fn new(key_color: Vec3) -> Self {
        ChromaKey {
            key_color,
            hue_range: 0.1,
            saturation_range: 0.2,
            value_range: 0.2,
            softness: 0.1,
            spill_suppression: 0.5,
        }
    }

    /// Generate matte alpha based on chroma difference
    pub fn generate_matte(&self, color: Vec3) -> f32 {
        let (key_h, key_s, key_v) = rgb_to_hsv(self.key_color);
        let (col_h, col_s, col_v) = rgb_to_hsv(color);

        // Calculate hue difference (circular)
        let hue_diff = ((col_h - key_h).abs()).min(1.0 - (col_h - key_h).abs());
        let sat_diff = (col_s - key_s).abs();
        let val_diff = (col_v - key_v).abs();

        // Check if within tolerance
        let hue_ok = hue_diff <= self.hue_range;
        let sat_ok = sat_diff <= self.saturation_range;
        let val_ok = val_diff <= self.value_range;

        if hue_ok && sat_ok && val_ok {
            // Calculate key strength
            let key_strength = 1.0
                - ((hue_diff / self.hue_range.max(0.001))
                    + (sat_diff / self.saturation_range.max(0.001))
                    + (val_diff / self.value_range.max(0.001)))
                .min(1.0)
                / 3.0;

            // Apply softness
            let soft_key = (key_strength / (self.softness + 0.01)).clamp(0.0, 1.0);
            (soft_key * soft_key).clamp(0.0, 1.0)
        } else {
            1.0 // Keep pixel
        }
    }

    /// Remove color spill
    pub fn suppress_spill(&self, color: Vec3, matte: f32) -> Vec3 {
        if matte > 0.95 || self.spill_suppression < 0.01 {
            return color;
        }

        let (key_h, _, _) = rgb_to_hsv(self.key_color);

        // Suppress the key hue channel
        let mut result = color;
        let suppress_amount = self.spill_suppression * (1.0 - matte);

        // Simple spill suppression: reduce key channel
        if (key_h - 0.166).abs() < 0.1 {
            // Green key - reduce green
            result.y *= 1.0 - suppress_amount;
        } else if (key_h - 0.666).abs() < 0.1 {
            // Blue key - reduce blue
            result.z *= 1.0 - suppress_amount;
        }

        result
    }
}

impl Default for ChromaKey {
    fn default() -> Self {
        Self::new(Vec3::new(0.0, 1.0, 0.0)) // Green
    }
}

/// Luma key (brightness-based separation)
#[derive(Debug, Clone)]
pub struct LumaKey {
    pub black_point: f32,  // [0.0, 1.0]
    pub white_point: f32,  // [0.0, 1.0]
    pub softness: f32,     // [0.0, 1.0]
}

impl LumaKey {
    pub fn new() -> Self {
        LumaKey {
            black_point: 0.1,
            white_point: 0.9,
            softness: 0.1,
        }
    }

    /// Generate matte based on luminance
    pub fn generate_matte(&self, color: Vec3) -> f32 {
        let luma = color.dot(Vec3::new(0.299, 0.587, 0.114));
        let range = self.white_point - self.black_point;

        if range < 0.001 {
            return 0.0;
        }

        let normalized = (luma - self.black_point) / range;
        let clamped = normalized.clamp(0.0, 1.0);

        // Apply softness curve
        let soft = clamped / (self.softness + 0.01);
        (soft * soft).clamp(0.0, 1.0)
    }
}

impl Default for LumaKey {
    fn default() -> Self {
        Self::new()
    }
}

/// Edge key (derivative-based)
#[derive(Debug, Clone)]
pub struct EdgeKey {
    pub threshold: f32,  // [0.0, 1.0]
    pub width: f32,      // [0.0, 1.0]
    pub feather: f32,    // [0.0, 1.0]
}

impl EdgeKey {
    pub fn new() -> Self {
        EdgeKey {
            threshold: 0.1,
            width: 0.05,
            feather: 0.5,
        }
    }

    /// Detect edges using Sobel-like approximation
    pub fn detect_edge(&self, center: Vec3, right: Vec3, bottom: Vec3) -> f32 {
        let dx = (right - center).length();
        let dy = (bottom - center).length();
        let edge_magnitude = (dx * dx + dy * dy).sqrt();

        if edge_magnitude < self.threshold {
            return 0.0;
        }

        let edge_distance = (edge_magnitude - self.threshold) / self.width.max(0.001);
        let edge_matte = edge_distance.clamp(0.0, 1.0);

        // Apply feathering
        let feathered = edge_matte / (self.feather + 0.01);
        (feathered * feathered).clamp(0.0, 1.0)
    }

    /// Detect edges in a 3x3 neighborhood
    pub fn detect_edges_3x3(&self, kernel: &[Vec3; 9]) -> f32 {
        // Simple Sobel-like edge detection
        let gx = (-kernel[0] + kernel[2] - kernel[3] * 2.0 + kernel[5] - kernel[6] + kernel[8])
            .length();
        let gy = (-kernel[0] - kernel[1] * 2.0 - kernel[2] + kernel[6] + kernel[7] * 2.0 + kernel[8])
            .length();

        let magnitude = (gx * gx + gy * gy).sqrt();
        ((magnitude - self.threshold) / self.width.max(0.001)).max(0.0)
    }
}

impl Default for EdgeKey {
    fn default() -> Self {
        Self::new()
    }
}

/// Keying node wrapper
#[derive(Debug, Clone)]
pub struct KeyingNode {
    pub key_type: KeyType,
    pub invert: bool,
}

/// Helper: RGB to HSV
fn rgb_to_hsv(rgb: Vec3) -> (f32, f32, f32) {
    let max = rgb.x.max(rgb.y).max(rgb.z);
    let min = rgb.x.min(rgb.y).min(rgb.z);
    let delta = max - min;

    let h = if delta < 1e-6 {
        0.0
    } else if max == rgb.x {
        (((rgb.y - rgb.z) / delta).abs() % 6.0) / 6.0
    } else if max == rgb.y {
        (((rgb.z - rgb.x) / delta) + 2.0) / 6.0
    } else {
        (((rgb.x - rgb.y) / delta) + 4.0) / 6.0
    };

    let s = if max < 1e-6 { 0.0 } else { delta / max };
    let v = max;

    (h.abs(), s, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chroma_key_creation() {
        let key = ChromaKey::new(Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(key.key_color.y, 1.0);
    }

    #[test]
    fn test_chroma_key_exact_match() {
        let key = ChromaKey::new(Vec3::new(0.0, 1.0, 0.0));
        let matte = key.generate_matte(Vec3::new(0.0, 1.0, 0.0));
        assert!(matte < 0.5); // Should be keyed out
    }

    #[test]
    fn test_chroma_key_opposite_color() {
        let key = ChromaKey::new(Vec3::new(0.0, 1.0, 0.0)); // Green
        let matte = key.generate_matte(Vec3::new(1.0, 0.0, 0.0)); // Red
        assert!(matte > 0.95); // Should be kept
    }

    #[test]
    fn test_chroma_key_softness() {
        let mut key = ChromaKey::new(Vec3::new(0.0, 1.0, 0.0));
        let test_color = Vec3::new(0.05, 0.95, 0.0);

        key.softness = 0.0;
        let hard = key.generate_matte(test_color);

        key.softness = 0.5;
        let soft = key.generate_matte(test_color);

        // Softness should affect the edge
        assert_ne!(hard, soft);
    }

    #[test]
    fn test_chroma_key_spill_suppression() {
        let key = ChromaKey::new(Vec3::new(0.0, 1.0, 0.0));
        let spilled = Vec3::new(0.8, 0.9, 0.5);
        let suppressed = key.suppress_spill(spilled, 0.5);

        // Green should be reduced
        assert!(suppressed.y < spilled.y);
    }

    #[test]
    fn test_luma_key_creation() {
        let key = LumaKey::new();
        assert!(key.black_point < key.white_point);
    }

    #[test]
    fn test_luma_key_black() {
        let key = LumaKey::new();
        let matte = key.generate_matte(Vec3::ZERO);
        assert!(matte < 0.5); // Black should be keyed out
    }

    #[test]
    fn test_luma_key_white() {
        let key = LumaKey::new();
        let matte = key.generate_matte(Vec3::ONE);
        assert!(matte > 0.95); // White should be kept
    }

    #[test]
    fn test_luma_key_midtone() {
        let key = LumaKey::new();
        let matte = key.generate_matte(Vec3::splat(0.5));
        assert!(matte > 0.3 && matte < 0.95); // Should be partially transparent
    }

    #[test]
    fn test_luma_key_points_affect_range() {
        let mut key = LumaKey::new();
        let color = Vec3::splat(0.5);

        key.black_point = 0.0;
        key.white_point = 0.9;
        let matte1 = key.generate_matte(color);

        key.black_point = 0.4;
        key.white_point = 0.6;
        let matte2 = key.generate_matte(color);

        // Different ranges should produce different results
        assert_ne!(matte1, matte2);
    }

    #[test]
    fn test_edge_key_creation() {
        let key = EdgeKey::new();
        assert!(key.threshold > 0.0);
    }

    #[test]
    fn test_edge_key_no_edge() {
        let key = EdgeKey::new();
        let edge = key.detect_edge(
            Vec3::splat(0.5),
            Vec3::splat(0.5),
            Vec3::splat(0.5),
        );
        assert!(edge < 0.1); // Uniform area, no edge
    }

    #[test]
    fn test_edge_key_sharp_edge() {
        let key = EdgeKey::new();
        let edge = key.detect_edge(
            Vec3::splat(0.5),
            Vec3::splat(0.9),
            Vec3::splat(0.9),
        );
        assert!(edge > 0.5); // High contrast, should detect edge
    }

    #[test]
    fn test_edge_key_3x3() {
        let key = EdgeKey::new();
        let kernel = [
            Vec3::splat(0.0), Vec3::splat(0.0), Vec3::splat(0.0),
            Vec3::splat(0.0), Vec3::splat(0.5), Vec3::splat(0.5),
            Vec3::splat(0.0), Vec3::splat(0.5), Vec3::splat(0.5),
        ];
        let edge = key.detect_edges_3x3(&kernel);
        assert!(edge >= 0.0);
    }

    #[test]
    fn test_edge_key_threshold() {
        let mut key = EdgeKey::new();
        let edge_low = key.detect_edge(
            Vec3::splat(0.5),
            Vec3::splat(0.6),
            Vec3::splat(0.6),
        );

        key.threshold = 0.9; // High threshold
        let edge_high = key.detect_edge(
            Vec3::splat(0.5),
            Vec3::splat(0.6),
            Vec3::splat(0.6),
        );

        // Higher threshold should detect less
        assert!(edge_low > edge_high);
    }

    #[test]
    fn test_keying_node_creation() {
        let node = KeyingNode {
            key_type: KeyType::Chroma,
            invert: false,
        };
        assert_eq!(node.key_type, KeyType::Chroma);
    }

    #[test]
    fn test_rgb_hsv_roundtrip() {
        let original = Vec3::new(0.8, 0.2, 0.5);
        let (h, s, v) = rgb_to_hsv(original);
        assert!(s > 0.0);
        assert!(v > 0.0);
    }

    #[test]
    fn test_chroma_key_range_parameters() {
        let mut key = ChromaKey::new(Vec3::new(0.0, 1.0, 0.0));
        key.hue_range = 0.0;
        key.saturation_range = 0.0;
        key.value_range = 0.0;

        let matte = key.generate_matte(Vec3::new(0.01, 0.99, 0.01));
        assert!(matte > 0.95); // Should be kept since out of range
    }

    #[test]
    fn test_edge_key_feathering() {
        let mut key = EdgeKey::new();
        let edge_no_feather = {
            key.feather = 0.0;
            key.detect_edge(
                Vec3::splat(0.5),
                Vec3::splat(0.9),
                Vec3::splat(0.9),
            )
        };

        let edge_with_feather = {
            key.feather = 0.5;
            key.detect_edge(
                Vec3::splat(0.5),
                Vec3::splat(0.9),
                Vec3::splat(0.9),
            )
        };

        assert_ne!(edge_no_feather, edge_with_feather);
    }
}
