//! Grooming tools for hair and cloth sculpting with deterministic brushes.
//!
//! Smooth, curl, comb, and length-adjust brushes modify hair/cloth interactively.
//! All brush operations are deterministic when applied in the same order.

use glam::Vec3;

/// Brush modes for different grooming effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushMode {
    Smooth,     // Smooth out strands
    Curl,       // Add curl/wave
    Comb,       // Align strands
    Lengthen,   // Extend strands
    Shorten,    // Reduce length
    Thicken,    // Increase density
    Thin,       // Reduce density
    Paint,      // Paint custom material
}

/// A grooming brush for styling hair and cloth.
#[derive(Clone, Debug)]
pub struct GroomingBrush {
    /// Brush mode/operation.
    pub mode: BrushMode,
    /// Center position of brush in world space.
    pub position: Vec3,
    /// Brush radius.
    pub radius: f32,
    /// Brush strength (0 = no effect, 1 = maximum).
    pub strength: f32,
    /// Brush falloff (0 = hard edge, 1 = smooth falloff).
    pub falloff: f32,
    /// Brush direction for directional operations.
    pub direction: Vec3,
    /// Brush hardness (0 = very soft, 1 = very hard).
    pub hardness: f32,
}

/// A batch of strands to be operated on together.
#[derive(Clone, Debug)]
pub struct StrandBatch {
    /// Strand indices in the batch.
    pub strand_indices: Vec<usize>,
    /// Layer or group identifier.
    pub layer_id: u32,
    /// Batch name for UI.
    pub name: String,
}

impl Default for GroomingBrush {
    fn default() -> Self {
        GroomingBrush {
            mode: BrushMode::Smooth,
            position: Vec3::ZERO,
            radius: 0.1,
            strength: 0.5,
            falloff: 0.5,
            direction: Vec3::Y,
            hardness: 0.5,
        }
    }
}

impl GroomingBrush {
    /// Create a new brush with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set brush mode.
    pub fn set_mode(&mut self, mode: BrushMode) {
        self.mode = mode;
    }

    /// Set brush position.
    pub fn set_position(&mut self, pos: Vec3) {
        self.position = pos;
    }

    /// Set brush radius.
    pub fn set_radius(&mut self, radius: f32) {
        self.radius = radius.max(0.001);
    }

    /// Set brush strength (0-1).
    pub fn set_strength(&mut self, strength: f32) {
        self.strength = strength.clamp(0.0, 1.0);
    }

    /// Set brush falloff (0-1).
    pub fn set_falloff(&mut self, falloff: f32) {
        self.falloff = falloff.clamp(0.0, 1.0);
    }

    /// Set brush direction.
    pub fn set_direction(&mut self, direction: Vec3) {
        self.direction = direction.normalize_or_zero();
    }

    /// Set brush hardness (0-1).
    pub fn set_hardness(&mut self, hardness: f32) {
        self.hardness = hardness.clamp(0.0, 1.0);
    }

    /// Calculate brush influence at a given position.
    pub fn get_influence(&self, pos: Vec3) -> f32 {
        let dist = (pos - self.position).length();

        if dist > self.radius {
            return 0.0;
        }

        let normalized_dist = dist / self.radius;
        let hard_falloff = normalized_dist.powf(self.hardness + 0.5);
        let soft_influence = 1.0 - hard_falloff;
        let falloff_blend = soft_influence * self.falloff + (1.0 - self.falloff) * (1.0 - normalized_dist);

        falloff_blend * self.strength
    }

    /// Apply smooth brush to a strand position.
    pub fn apply_smooth(&self, current_pos: Vec3, neighbor_average: Vec3) -> Vec3 {
        let influence = self.get_influence(current_pos);
        current_pos.lerp(neighbor_average, influence)
    }

    /// Apply curl brush to a strand position.
    pub fn apply_curl(&self, current_pos: Vec3, strand_root: Vec3) -> Vec3 {
        let influence = self.get_influence(current_pos);

        // Create spiral around root.
        let from_root = current_pos - strand_root;
        let dist_from_root = from_root.length();

        if dist_from_root > 1e-6 {
            let angle = (current_pos.x * current_pos.z * 10.0).sin() * influence * 0.5;
            let rotation = glam::Quat::from_axis_angle(self.direction, angle);
            let rotated = rotation * from_root;

            strand_root + rotated
        } else {
            current_pos
        }
    }

    /// Apply comb brush to align strands.
    pub fn apply_comb(&self, current_pos: Vec3) -> Vec3 {
        let influence = self.get_influence(current_pos);
        current_pos + self.direction * influence * 0.01
    }

    /// Apply lengthen brush.
    pub fn apply_lengthen(&self, current_pos: Vec3, strand_root: Vec3) -> Vec3 {
        let influence = self.get_influence(current_pos);
        let from_root = current_pos - strand_root;

        if from_root.length() > 1e-6 {
            let extended = from_root * (1.0 + influence * 0.1);
            strand_root + extended
        } else {
            current_pos
        }
    }

    /// Apply shorten brush.
    pub fn apply_shorten(&self, current_pos: Vec3, strand_root: Vec3) -> Vec3 {
        let influence = self.get_influence(current_pos);
        let from_root = current_pos - strand_root;

        if from_root.length() > 1e-6 {
            let shortened = from_root * (1.0 - influence * 0.1).max(0.1);
            strand_root + shortened
        } else {
            current_pos
        }
    }
}

impl StrandBatch {
    /// Create a new strand batch.
    pub fn new(layer_id: u32, name: String) -> Self {
        StrandBatch {
            strand_indices: Vec::new(),
            layer_id,
            name,
        }
    }

    /// Add a strand index to the batch.
    pub fn add_strand(&mut self, index: usize) {
        self.strand_indices.push(index);
    }

    /// Add multiple strand indices to the batch.
    pub fn add_strands(&mut self, indices: Vec<usize>) {
        self.strand_indices.extend(indices);
    }

    /// Remove a strand index from the batch.
    pub fn remove_strand(&mut self, index: usize) {
        self.strand_indices.retain(|&i| i != index);
    }

    /// Get strand count in batch.
    pub fn count(&self) -> usize {
        self.strand_indices.len()
    }

    /// Clear all strands from batch.
    pub fn clear(&mut self) {
        self.strand_indices.clear();
    }

    /// Check if batch contains a strand.
    pub fn contains(&self, index: usize) -> bool {
        self.strand_indices.contains(&index)
    }

    /// Get strands in a range.
    pub fn get_range(&self, start: usize, end: usize) -> Vec<usize> {
        self.strand_indices.iter()
            .filter(|&&i| i >= start && i < end)
            .copied()
            .collect()
    }

    /// Sort strand indices.
    pub fn sort(&mut self) {
        self.strand_indices.sort();
    }

    /// Reverse strand order.
    pub fn reverse(&mut self) {
        self.strand_indices.reverse();
    }
}

/// Grooming system managing brushes and strand batches.
pub struct GroomingSystem {
    /// Active brushes.
    pub brushes: Vec<GroomingBrush>,
    /// Strand batches for organization.
    pub batches: Vec<StrandBatch>,
    /// Whether to apply changes immediately.
    pub realtime: bool,
    /// Undo/redo buffer frame count.
    pub undo_depth: usize,
}

impl Default for GroomingSystem {
    fn default() -> Self {
        GroomingSystem {
            brushes: Vec::new(),
            batches: Vec::new(),
            realtime: true,
            undo_depth: 10,
        }
    }
}

impl GroomingSystem {
    /// Create a new grooming system.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a brush to the system.
    pub fn add_brush(&mut self, brush: GroomingBrush) -> usize {
        let idx = self.brushes.len();
        self.brushes.push(brush);
        idx
    }

    /// Remove a brush by index.
    pub fn remove_brush(&mut self, idx: usize) {
        if idx < self.brushes.len() {
            self.brushes.remove(idx);
        }
    }

    /// Create a new strand batch.
    pub fn create_batch(&mut self, name: String) -> usize {
        let idx = self.batches.len();
        self.batches.push(StrandBatch::new(idx as u32, name));
        idx
    }

    /// Remove a batch by index.
    pub fn remove_batch(&mut self, idx: usize) {
        if idx < self.batches.len() {
            self.batches.remove(idx);
        }
    }

    /// Get a batch by index.
    pub fn get_batch(&mut self, idx: usize) -> Option<&mut StrandBatch> {
        self.batches.get_mut(idx)
    }

    /// Apply all active brushes to a position.
    pub fn apply_all_brushes(&self, current_pos: Vec3, strand_root: Vec3, mode: BrushMode) -> Vec3 {
        let mut result = current_pos;

        for brush in &self.brushes {
            if brush.mode != mode {
                continue;
            }

            result = match brush.mode {
                BrushMode::Smooth => {
                    brush.apply_smooth(result, strand_root)
                }
                BrushMode::Curl => {
                    brush.apply_curl(result, strand_root)
                }
                BrushMode::Comb => {
                    brush.apply_comb(result)
                }
                BrushMode::Lengthen => {
                    brush.apply_lengthen(result, strand_root)
                }
                BrushMode::Shorten => {
                    brush.apply_shorten(result, strand_root)
                }
                _ => result,
            };
        }

        result
    }

    /// Set realtime mode.
    pub fn set_realtime(&mut self, realtime: bool) {
        self.realtime = realtime;
    }

    /// Set undo depth.
    pub fn set_undo_depth(&mut self, depth: usize) {
        self.undo_depth = depth.max(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_brush_creation() {
        let brush = GroomingBrush::new();
        assert_eq!(brush.mode, BrushMode::Smooth);
        assert!(brush.radius > 0.0);
    }

    #[test]
    fn test_set_mode() {
        let mut brush = GroomingBrush::new();
        brush.set_mode(BrushMode::Curl);
        assert_eq!(brush.mode, BrushMode::Curl);
    }

    #[test]
    fn test_set_position() {
        let mut brush = GroomingBrush::new();
        let pos = Vec3::new(1.0, 2.0, 3.0);
        brush.set_position(pos);
        assert_eq!(brush.position, pos);
    }

    #[test]
    fn test_set_radius() {
        let mut brush = GroomingBrush::new();
        brush.set_radius(0.5);
        assert_eq!(brush.radius, 0.5);

        brush.set_radius(0.0001);
        assert_eq!(brush.radius, 0.001); // Clamped to minimum
    }

    #[test]
    fn test_set_strength() {
        let mut brush = GroomingBrush::new();
        brush.set_strength(0.75);
        assert_eq!(brush.strength, 0.75);

        brush.set_strength(1.5);
        assert_eq!(brush.strength, 1.0); // Clamped
    }

    #[test]
    fn test_set_falloff() {
        let mut brush = GroomingBrush::new();
        brush.set_falloff(0.8);
        assert_eq!(brush.falloff, 0.8);
    }

    #[test]
    fn test_set_direction() {
        let mut brush = GroomingBrush::new();
        let dir = Vec3::new(1.0, 1.0, 1.0);
        brush.set_direction(dir);
        // Direction should be normalized
        assert!((brush.direction.length() - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_set_hardness() {
        let mut brush = GroomingBrush::new();
        brush.set_hardness(0.9);
        assert_eq!(brush.hardness, 0.9);
    }

    #[test]
    fn test_get_influence_at_center() {
        let mut brush = GroomingBrush::new();
        brush.set_position(Vec3::ZERO);
        brush.set_radius(1.0);
        brush.set_strength(1.0);

        let influence = brush.get_influence(Vec3::ZERO);
        assert!(influence > 0.5); // Center should have high influence
    }

    #[test]
    fn test_get_influence_outside_radius() {
        let mut brush = GroomingBrush::new();
        brush.set_position(Vec3::ZERO);
        brush.set_radius(1.0);

        let influence = brush.get_influence(Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(influence, 0.0); // Outside radius
    }

    #[test]
    fn test_get_influence_falloff() {
        let mut brush = GroomingBrush::new();
        brush.set_position(Vec3::ZERO);
        brush.set_radius(1.0);
        brush.set_falloff(0.0); // Hard edge
        brush.set_strength(1.0);

        let influence_edge = brush.get_influence(Vec3::new(0.9, 0.0, 0.0));
        assert!(influence_edge > 0.0);
    }

    #[test]
    fn test_apply_smooth() {
        let brush = GroomingBrush::new();
        let current = Vec3::new(1.0, 0.0, 0.0);
        let average = Vec3::new(0.0, 0.0, 0.0);

        let result = brush.apply_smooth(current, average);
        assert!(result.is_finite());
    }

    #[test]
    fn test_apply_curl() {
        let mut brush = GroomingBrush::new();
        brush.set_position(Vec3::ZERO);
        brush.set_radius(10.0);

        let current = Vec3::new(1.0, 1.0, 0.0);
        let root = Vec3::ZERO;

        let result = brush.apply_curl(current, root);
        assert!(result.is_finite());
    }

    #[test]
    fn test_apply_comb() {
        let mut brush = GroomingBrush::new();
        brush.set_position(Vec3::ZERO);
        brush.set_radius(10.0);
        brush.set_direction(Vec3::Y);

        let current = Vec3::new(1.0, 0.0, 0.0);
        let result = brush.apply_comb(current);

        assert!(result.is_finite());
        assert!(result.y > current.y); // Should move in direction
    }

    #[test]
    fn test_apply_lengthen() {
        let mut brush = GroomingBrush::new();
        brush.set_position(Vec3::new(0.5, 1.0, 0.0));
        brush.set_radius(10.0);

        let current = Vec3::new(1.0, 2.0, 0.0);
        let root = Vec3::ZERO;

        let result = brush.apply_lengthen(current, root);
        let dist_before = (current - root).length();
        let dist_after = (result - root).length();

        assert!(dist_after >= dist_before); // Should extend
    }

    #[test]
    fn test_apply_shorten() {
        let mut brush = GroomingBrush::new();
        brush.set_position(Vec3::new(0.5, 1.0, 0.0));
        brush.set_radius(10.0);

        let current = Vec3::new(1.0, 2.0, 0.0);
        let root = Vec3::ZERO;

        let result = brush.apply_shorten(current, root);
        let dist_before = (current - root).length();
        let dist_after = (result - root).length();

        assert!(dist_after <= dist_before); // Should shorten
    }

    #[test]
    fn test_strand_batch_creation() {
        let batch = StrandBatch::new(0, "Layer 1".to_string());
        assert_eq!(batch.layer_id, 0);
        assert_eq!(batch.name, "Layer 1");
        assert_eq!(batch.count(), 0);
    }

    #[test]
    fn test_add_strand_to_batch() {
        let mut batch = StrandBatch::new(0, "Layer 1".to_string());
        batch.add_strand(0);
        batch.add_strand(1);

        assert_eq!(batch.count(), 2);
        assert!(batch.contains(0));
        assert!(batch.contains(1));
    }

    #[test]
    fn test_add_strands_to_batch() {
        let mut batch = StrandBatch::new(0, "Layer 1".to_string());
        batch.add_strands(vec![0, 1, 2, 3]);

        assert_eq!(batch.count(), 4);
    }

    #[test]
    fn test_remove_strand_from_batch() {
        let mut batch = StrandBatch::new(0, "Layer 1".to_string());
        batch.add_strands(vec![0, 1, 2]);
        batch.remove_strand(1);

        assert_eq!(batch.count(), 2);
        assert!(!batch.contains(1));
    }

    #[test]
    fn test_clear_batch() {
        let mut batch = StrandBatch::new(0, "Layer 1".to_string());
        batch.add_strands(vec![0, 1, 2]);
        batch.clear();

        assert_eq!(batch.count(), 0);
    }

    #[test]
    fn test_sort_batch() {
        let mut batch = StrandBatch::new(0, "Layer 1".to_string());
        batch.add_strands(vec![3, 1, 2, 0]);
        batch.sort();

        assert_eq!(batch.strand_indices, vec![0, 1, 2, 3]);
    }

    #[test]
    fn test_reverse_batch() {
        let mut batch = StrandBatch::new(0, "Layer 1".to_string());
        batch.add_strands(vec![0, 1, 2, 3]);
        batch.reverse();

        assert_eq!(batch.strand_indices, vec![3, 2, 1, 0]);
    }

    #[test]
    fn test_get_range() {
        let mut batch = StrandBatch::new(0, "Layer 1".to_string());
        batch.add_strands(vec![0, 1, 2, 3, 4, 5]);

        let range = batch.get_range(1, 4);
        assert_eq!(range, vec![1, 2, 3]);
    }

    #[test]
    fn test_grooming_system_creation() {
        let system = GroomingSystem::new();
        assert_eq!(system.brushes.len(), 0);
        assert_eq!(system.batches.len(), 0);
    }

    #[test]
    fn test_add_brush_to_system() {
        let mut system = GroomingSystem::new();
        let brush = GroomingBrush::new();
        let idx = system.add_brush(brush);

        assert_eq!(idx, 0);
        assert_eq!(system.brushes.len(), 1);
    }

    #[test]
    fn test_remove_brush_from_system() {
        let mut system = GroomingSystem::new();
        system.add_brush(GroomingBrush::new());
        system.add_brush(GroomingBrush::new());

        system.remove_brush(0);
        assert_eq!(system.brushes.len(), 1);
    }

    #[test]
    fn test_create_batch_in_system() {
        let mut system = GroomingSystem::new();
        let idx = system.create_batch("Hair Layer".to_string());

        assert_eq!(idx, 0);
        assert_eq!(system.batches.len(), 1);
    }

    #[test]
    fn test_set_realtime() {
        let mut system = GroomingSystem::new();
        system.set_realtime(false);
        assert!(!system.realtime);
    }

    #[test]
    fn test_set_undo_depth() {
        let mut system = GroomingSystem::new();
        system.set_undo_depth(20);
        assert_eq!(system.undo_depth, 20);

        system.set_undo_depth(0);
        assert_eq!(system.undo_depth, 1); // Clamped to minimum
    }

    #[test]
    fn test_apply_all_brushes() {
        let mut system = GroomingSystem::new();
        let mut brush = GroomingBrush::new();
        brush.set_mode(BrushMode::Smooth);
        brush.set_position(Vec3::new(0.5, 0.5, 0.0));
        brush.set_radius(10.0);

        system.add_brush(brush);

        let current = Vec3::new(1.0, 1.0, 0.0);
        let root = Vec3::ZERO;

        let result = system.apply_all_brushes(current, root, BrushMode::Smooth);
        assert!(result.is_finite());
    }

    #[test]
    fn test_deterministic_brush_influence() {
        let mut brush1 = GroomingBrush::new();
        let mut brush2 = GroomingBrush::new();

        brush1.set_position(Vec3::new(1.0, 0.0, 0.0));
        brush2.set_position(Vec3::new(1.0, 0.0, 0.0));

        let pos = Vec3::new(0.5, 0.5, 0.0);

        let inf1 = brush1.get_influence(pos);
        let inf2 = brush2.get_influence(pos);

        assert_eq!(inf1, inf2); // Deterministic
    }

    #[test]
    fn test_multiple_brush_modes() {
        let mut system = GroomingSystem::new();

        for _ in 0..5 {
            let brush = GroomingBrush::new();
            system.add_brush(brush);
        }

        assert_eq!(system.brushes.len(), 5);
    }

    #[test]
    fn test_batch_operations_in_sequence() {
        let mut batch = StrandBatch::new(0, "Test".to_string());

        batch.add_strand(0);
        batch.add_strand(1);
        batch.add_strand(2);
        assert_eq!(batch.count(), 3);

        batch.remove_strand(1);
        assert_eq!(batch.count(), 2);

        batch.add_strand(3);
        assert_eq!(batch.count(), 3);

        batch.sort();
        assert_eq!(batch.strand_indices, vec![0, 2, 3]);
    }

    #[test]
    fn test_influence_varies_with_distance() {
        let mut brush = GroomingBrush::new();
        brush.set_position(Vec3::ZERO);
        brush.set_radius(1.0);
        brush.set_strength(1.0);

        let influence_close = brush.get_influence(Vec3::new(0.1, 0.0, 0.0));
        let influence_far = brush.get_influence(Vec3::new(0.9, 0.0, 0.0));

        assert!(influence_close > influence_far);
    }

    #[test]
    fn test_normalized_direction() {
        let mut brush = GroomingBrush::new();
        brush.set_direction(Vec3::new(10.0, 0.0, 0.0));

        assert!((brush.direction.length() - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_zero_direction_normalized() {
        let mut brush = GroomingBrush::new();
        brush.set_direction(Vec3::ZERO); // Edge case

        // Should handle gracefully (normalize_or_zero returns ZERO for zero vec)
        assert_eq!(brush.direction, Vec3::ZERO);
    }

    #[test]
    fn test_all_brush_modes() {
        let modes = vec![
            BrushMode::Smooth,
            BrushMode::Curl,
            BrushMode::Comb,
            BrushMode::Lengthen,
            BrushMode::Shorten,
            BrushMode::Thicken,
            BrushMode::Thin,
            BrushMode::Paint,
        ];

        for mode in modes {
            let mut brush = GroomingBrush::new();
            brush.set_mode(mode);
            assert_eq!(brush.mode, mode);
        }
    }
}
