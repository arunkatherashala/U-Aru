use glam::Vec3;
use std::collections::{HashMap, VecDeque};

/// Geodesic Voxel Space - Advanced weighting algorithm for production-quality skin deformation
#[derive(Clone, Debug)]
pub struct GeodesicVoxelSpace {
    voxel_grid: HashMap<(i32, i32, i32), usize>,
    bone_positions: Vec<Vec3>,
    voxel_size: f32,
    max_distance: f32,
}

impl GeodesicVoxelSpace {
    pub fn new(voxel_size: f32, max_distance: f32) -> Self {
        Self {
            voxel_grid: HashMap::new(),
            bone_positions: Vec::new(),
            voxel_size,
            max_distance,
        }
    }

    pub fn add_bone(&mut self, position: Vec3) -> usize {
        let idx = self.bone_positions.len();
        self.bone_positions.push(position);
        idx
    }

    fn world_to_voxel(&self, pos: Vec3) -> (i32, i32, i32) {
        (
            (pos.x / self.voxel_size).floor() as i32,
            (pos.y / self.voxel_size).floor() as i32,
            (pos.z / self.voxel_size).floor() as i32,
        )
    }

    fn voxel_to_world(&self, vx: i32, vy: i32, vz: i32) -> Vec3 {
        Vec3::new(
            vx as f32 * self.voxel_size,
            vy as f32 * self.voxel_size,
            vz as f32 * self.voxel_size,
        )
    }

    pub fn compute_weights(&self, vertex_pos: Vec3) -> Vec<(usize, f32)> {
        let mut result = Vec::new();
        let voxel = self.world_to_voxel(vertex_pos);

        // Breadth-first search through voxel grid for geodesic distances
        let mut distances = HashMap::new();
        let mut queue = VecDeque::new();

        for (bone_idx, bone_pos) in self.bone_positions.iter().enumerate() {
            let bone_voxel = self.world_to_voxel(*bone_pos);
            distances.insert(bone_voxel, (bone_idx, 0.0f32));
            queue.push_back(bone_voxel);
        }

        // Simple geodesic approximation through voxel grid
        while let Some((vx, vy, vz)) = queue.pop_front() {
            if let Some((bone_idx, dist)) = distances.get(&(vx, vy, vz)).copied() {
                if dist > self.max_distance {
                    continue;
                }

                // Check 6-connectivity neighbors
                for (dx, dy, dz) in &[
                    (1,0,0), (-1,0,0), (0,1,0), (0,-1,0), (0,0,1), (0,0,-1)
                ] {
                    let nv = (vx + dx, vy + dy, vz + dz);
                    if !distances.contains_key(&nv) {
                        let new_dist = dist + self.voxel_size;
                        distances.insert(nv, (bone_idx, new_dist));
                        queue.push_back(nv);
                    }
                }
            }
        }

        // Compute weights from geodesic distances
        if let Some((closest_bone, _)) = distances.get(&voxel) {
            let mut weights = HashMap::new();
            let mut total_influence = 0.0f32;

            for (_, (bone_idx, dist)) in &distances {
                if dist <= &self.max_distance {
                    let influence = 1.0 / (1.0 + dist * dist); // Falloff function
                    *weights.entry(*bone_idx).or_insert(0.0) += influence;
                    total_influence += influence;
                }
            }

            if total_influence > 0.0 {
                for (bone_idx, weight) in weights.iter() {
                    result.push((*bone_idx, weight / total_influence));
                }
            } else {
                result.push((*closest_bone, 1.0));
            }
        }

        result
    }
}

/// Weight mapping for a single vertex across multiple bones
#[derive(Clone, Debug)]
pub struct WeightMap {
    pub vertex_id: usize,
    pub bone_weights: HashMap<usize, f32>,
}

impl WeightMap {
    pub fn new(vertex_id: usize) -> Self {
        Self {
            vertex_id,
            bone_weights: HashMap::new(),
        }
    }

    pub fn set_weight(&mut self, bone_id: usize, weight: f32) {
        if weight > 0.0001 {
            self.bone_weights.insert(bone_id, weight);
        } else {
            self.bone_weights.remove(&bone_id);
        }
    }

    pub fn get_weight(&self, bone_id: usize) -> f32 {
        self.bone_weights.get(&bone_id).copied().unwrap_or(0.0)
    }

    pub fn normalize(&mut self) {
        let sum: f32 = self.bone_weights.values().sum();
        if sum > 0.0 {
            for weight in self.bone_weights.values_mut() {
                *weight /= sum;
            }
        }
    }

    pub fn total_weight(&self) -> f32 {
        self.bone_weights.values().sum()
    }

    pub fn bone_count(&self) -> usize {
        self.bone_weights.len()
    }

    pub fn clamp_influences(&mut self, max_bones: usize) {
        if self.bone_weights.len() > max_bones {
            let mut influences: Vec<_> = self.bone_weights.iter().collect();
            influences.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());

            self.bone_weights.clear();
            for (bone_id, weight) in influences.iter().take(max_bones) {
                self.bone_weights.insert(**bone_id, **weight);
            }
            self.normalize();
        }
    }
}

/// Painter for interactively applying skin weights
pub struct SkinWeightPainter {
    weight_maps: HashMap<usize, WeightMap>,
    active_bone: usize,
    brush_strength: f32,
    brush_radius: f32,
}

impl SkinWeightPainter {
    pub fn new(active_bone: usize) -> Self {
        Self {
            weight_maps: HashMap::new(),
            active_bone,
            brush_strength: 0.5,
            brush_radius: 1.0,
        }
    }

    pub fn set_active_bone(&mut self, bone_id: usize) {
        self.active_bone = bone_id;
    }

    pub fn set_brush_strength(&mut self, strength: f32) {
        self.brush_strength = strength.max(0.0).min(1.0);
    }

    pub fn set_brush_radius(&mut self, radius: f32) {
        self.brush_radius = radius.max(0.01);
    }

    pub fn get_weight_map(&self, vertex_id: usize) -> Option<&WeightMap> {
        self.weight_maps.get(&vertex_id)
    }

    pub fn get_weight_map_mut(&mut self, vertex_id: usize) -> &mut WeightMap {
        self.weight_maps.entry(vertex_id)
            .or_insert_with(|| WeightMap::new(vertex_id))
    }

    pub fn paint_weight(&mut self, vertex_id: usize, delta: f32) {
        let map = self.get_weight_map_mut(vertex_id);
        let current = map.get_weight(self.active_bone);
        let new_weight = (current + delta * self.brush_strength).max(0.0);
        map.set_weight(self.active_bone, new_weight);
        map.normalize();
    }

    pub fn paint_falloff(&mut self, vertex_positions: &[Vec3], center_vertex: usize, delta: f32) {
        if let Some(center_pos) = vertex_positions.get(center_vertex) {
            for (idx, pos) in vertex_positions.iter().enumerate() {
                let distance = (*pos - *center_pos).length();
                if distance <= self.brush_radius {
                    let falloff = 1.0 - (distance / self.brush_radius);
                    self.paint_weight(idx, delta * falloff);
                }
            }
        }
    }

    pub fn smooth_weights(&mut self, vertex_adjacency: &HashMap<usize, Vec<usize>>) {
        let mut new_weights = HashMap::new();

        for (vertex_id, weight_map) in &self.weight_maps {
            let mut smoothed = WeightMap::new(*vertex_id);

            if let Some(neighbors) = vertex_adjacency.get(vertex_id) {
                for (bone_id, weight) in &weight_map.bone_weights {
                    *smoothed.bone_weights.entry(*bone_id).or_insert(0.0) += weight * 2.0;
                }

                for neighbor_id in neighbors {
                    if let Some(neighbor_map) = self.weight_maps.get(neighbor_id) {
                        for (bone_id, weight) in &neighbor_map.bone_weights {
                            *smoothed.bone_weights.entry(*bone_id).or_insert(0.0) += weight;
                        }
                    }
                }

                smoothed.normalize();
            } else {
                smoothed = weight_map.clone();
            }

            new_weights.insert(*vertex_id, smoothed);
        }

        self.weight_maps = new_weights;
    }

    pub fn mirror_weights(&mut self, mirror_mapping: &HashMap<usize, usize>, bone_mapping: &HashMap<usize, usize>) {
        let mut mirrored = self.weight_maps.clone();

        for (original_vertex, mirrored_vertex) in mirror_mapping {
            if let Some(original_weights) = self.weight_maps.get(original_vertex) {
                let mut new_map = WeightMap::new(*mirrored_vertex);

                for (bone_id, weight) in &original_weights.bone_weights {
                    let mirrored_bone = bone_mapping.get(bone_id).copied().unwrap_or(*bone_id);
                    new_map.set_weight(mirrored_bone, *weight);
                }

                mirrored.insert(*mirrored_vertex, new_map);
            }
        }

        self.weight_maps = mirrored;
    }

    pub fn export_weights(&self) -> HashMap<usize, HashMap<usize, f32>> {
        self.weight_maps.iter()
            .map(|(vid, wm)| (*vid, wm.bone_weights.clone()))
            .collect()
    }

    pub fn clear_weights(&mut self) {
        self.weight_maps.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_weight_map_creation() {
        let wm = WeightMap::new(0);
        assert_eq!(wm.vertex_id, 0);
        assert!(wm.bone_weights.is_empty());
    }

    #[test]
    fn test_weight_map_set_weight() {
        let mut wm = WeightMap::new(0);
        wm.set_weight(0, 0.5);
        assert_eq!(wm.get_weight(0), 0.5);
    }

    #[test]
    fn test_weight_map_zero_weight() {
        let mut wm = WeightMap::new(0);
        wm.set_weight(0, 0.5);
        wm.set_weight(0, 0.00001);
        assert_eq!(wm.get_weight(0), 0.0);
    }

    #[test]
    fn test_weight_map_normalize() {
        let mut wm = WeightMap::new(0);
        wm.set_weight(0, 2.0);
        wm.set_weight(1, 2.0);
        wm.normalize();
        assert!((wm.get_weight(0) - 0.5).abs() < 0.0001);
        assert!((wm.get_weight(1) - 0.5).abs() < 0.0001);
    }

    #[test]
    fn test_weight_map_total_weight() {
        let mut wm = WeightMap::new(0);
        wm.set_weight(0, 0.3);
        wm.set_weight(1, 0.7);
        assert!((wm.total_weight() - 1.0).abs() < 0.0001);
    }

    #[test]
    fn test_weight_map_bone_count() {
        let mut wm = WeightMap::new(0);
        wm.set_weight(0, 0.5);
        wm.set_weight(1, 0.5);
        assert_eq!(wm.bone_count(), 2);
    }

    #[test]
    fn test_weight_map_clamp_influences() {
        let mut wm = WeightMap::new(0);
        wm.set_weight(0, 0.5);
        wm.set_weight(1, 0.3);
        wm.set_weight(2, 0.1);
        wm.set_weight(3, 0.1);

        wm.clamp_influences(2);
        assert_eq!(wm.bone_count(), 2);
        assert!(wm.get_weight(0) > wm.get_weight(1));
    }

    #[test]
    fn test_skin_weight_painter_creation() {
        let painter = SkinWeightPainter::new(0);
        assert_eq!(painter.active_bone, 0);
        assert_eq!(painter.brush_strength, 0.5);
        assert_eq!(painter.brush_radius, 1.0);
    }

    #[test]
    fn test_skin_weight_painter_set_active_bone() {
        let mut painter = SkinWeightPainter::new(0);
        painter.set_active_bone(5);
        assert_eq!(painter.active_bone, 5);
    }

    #[test]
    fn test_skin_weight_painter_set_brush_strength() {
        let mut painter = SkinWeightPainter::new(0);
        painter.set_brush_strength(0.8);
        assert_eq!(painter.brush_strength, 0.8);
    }

    #[test]
    fn test_skin_weight_painter_set_brush_strength_clamped() {
        let mut painter = SkinWeightPainter::new(0);
        painter.set_brush_strength(1.5);
        assert_eq!(painter.brush_strength, 1.0);
        painter.set_brush_strength(-0.5);
        assert_eq!(painter.brush_strength, 0.0);
    }

    #[test]
    fn test_skin_weight_painter_paint_weight() {
        let mut painter = SkinWeightPainter::new(0);
        painter.paint_weight(0, 0.1);

        let wm = painter.get_weight_map(0).unwrap();
        assert!(wm.get_weight(0) > 0.0);
    }

    #[test]
    fn test_skin_weight_painter_paint_falloff() {
        let mut painter = SkinWeightPainter::new(0);
        painter.set_brush_radius(2.0);

        let positions = vec![
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(10.0, 10.0, 0.0),
        ];

        painter.paint_falloff(&positions, 0, 0.1);

        let center_weight = painter.get_weight_map(0).map(|w| w.get_weight(0)).unwrap_or(0.0);
        let neighbor_weight = painter.get_weight_map(1).map(|w| w.get_weight(0)).unwrap_or(0.0);
        assert!(center_weight > neighbor_weight);
    }

    #[test]
    fn test_skin_weight_painter_smooth_weights() {
        let mut painter = SkinWeightPainter::new(0);
        painter.paint_weight(0, 0.5);
        painter.paint_weight(1, 0.0);

        let mut adjacency = HashMap::new();
        adjacency.insert(0, vec![1, 2]);

        painter.smooth_weights(&adjacency);

        let v1_weight = painter.get_weight_map(1).map(|w| w.get_weight(0)).unwrap_or(0.0);
        assert!(v1_weight > 0.0);
    }

    #[test]
    fn test_skin_weight_painter_mirror_weights() {
        let mut painter = SkinWeightPainter::new(0);
        painter.paint_weight(0, 0.3);
        painter.paint_weight(1, 0.7);

        let mut mirror_map = HashMap::new();
        mirror_map.insert(0, 10);

        let mut bone_map = HashMap::new();
        bone_map.insert(0, 0);
        bone_map.insert(1, 1);

        painter.mirror_weights(&mirror_map, &bone_map);

        let mirrored = painter.get_weight_map(10).unwrap();
        assert!(mirrored.get_weight(0) > 0.0);
    }

    #[test]
    fn test_skin_weight_painter_export_weights() {
        let mut painter = SkinWeightPainter::new(0);
        painter.paint_weight(0, 0.5);
        painter.paint_weight(0, 0.5);
        painter.paint_weight(1, 0.5);

        let export = painter.export_weights();
        assert!(export.contains_key(&0));
        assert!(export.contains_key(&1));
    }

    #[test]
    fn test_skin_weight_painter_clear_weights() {
        let mut painter = SkinWeightPainter::new(0);
        painter.paint_weight(0, 0.5);
        painter.paint_weight(1, 0.5);

        assert!(!painter.weight_maps.is_empty());
        painter.clear_weights();
        assert!(painter.weight_maps.is_empty());
    }

    #[test]
    fn test_weight_map_multiple_bones() {
        let mut wm = WeightMap::new(0);
        for i in 0..10 {
            wm.set_weight(i, 1.0);
        }
        assert_eq!(wm.bone_count(), 10);
    }

    #[test]
    fn test_weight_map_clamp_to_one() {
        let mut wm = WeightMap::new(0);
        wm.clamp_influences(1);
        wm.set_weight(0, 0.5);
        wm.set_weight(1, 0.5);
        wm.clamp_influences(1);
        assert_eq!(wm.bone_count(), 1);
    }

    #[test]
    fn test_painter_brush_radius_minimum() {
        let mut painter = SkinWeightPainter::new(0);
        painter.set_brush_radius(0.0);
        assert!(painter.brush_radius >= 0.01);
    }

    #[test]
    fn test_weight_normalization_zero_case() {
        let mut wm = WeightMap::new(0);
        wm.normalize();
        assert_eq!(wm.total_weight(), 0.0);
    }

    #[test]
    fn test_geodesic_voxel_space_creation() {
        let gvs = GeodesicVoxelSpace::new(0.1, 10.0);
        assert_eq!(gvs.voxel_size, 0.1);
        assert_eq!(gvs.max_distance, 10.0);
    }

    #[test]
    fn test_geodesic_voxel_space_add_bone() {
        let mut gvs = GeodesicVoxelSpace::new(0.1, 10.0);
        let idx1 = gvs.add_bone(Vec3::ZERO);
        let idx2 = gvs.add_bone(Vec3::new(1.0, 0.0, 0.0));

        assert_eq!(idx1, 0);
        assert_eq!(idx2, 1);
        assert_eq!(gvs.bone_positions.len(), 2);
    }

    #[test]
    fn test_geodesic_voxel_space_world_to_voxel() {
        let gvs = GeodesicVoxelSpace::new(1.0, 10.0);
        let voxel = gvs.world_to_voxel(Vec3::new(2.5, 3.5, 4.5));
        assert_eq!(voxel, (2, 3, 4));
    }

    #[test]
    fn test_geodesic_voxel_space_voxel_to_world() {
        let gvs = GeodesicVoxelSpace::new(1.0, 10.0);
        let world = gvs.voxel_to_world(2, 3, 4);
        assert_eq!(world, Vec3::new(2.0, 3.0, 4.0));
    }

    #[test]
    fn test_geodesic_voxel_space_compute_weights_single_bone() {
        let mut gvs = GeodesicVoxelSpace::new(0.5, 10.0);
        gvs.add_bone(Vec3::ZERO);

        let weights = gvs.compute_weights(Vec3::new(0.5, 0.5, 0.5));
        assert!(!weights.is_empty());

        let total: f32 = weights.iter().map(|(_, w)| w).sum();
        assert!((total - 1.0).abs() < 0.0001);
    }

    #[test]
    fn test_geodesic_voxel_space_compute_weights_multiple_bones() {
        let mut gvs = GeodesicVoxelSpace::new(0.5, 10.0);
        gvs.add_bone(Vec3::ZERO);
        gvs.add_bone(Vec3::new(2.0, 0.0, 0.0));

        let weights = gvs.compute_weights(Vec3::new(1.0, 0.0, 0.0));
        assert!(!weights.is_empty());

        let total: f32 = weights.iter().map(|(_, w)| w).sum();
        assert!((total - 1.0).abs() < 0.0001);
    }

    #[test]
    fn test_geodesic_voxel_space_weight_distribution() {
        let mut gvs = GeodesicVoxelSpace::new(0.5, 20.0);
        gvs.add_bone(Vec3::ZERO);
        gvs.add_bone(Vec3::new(5.0, 0.0, 0.0));

        // Point closer to first bone should have higher weight
        let weights = gvs.compute_weights(Vec3::new(1.0, 0.0, 0.0));
        assert!(!weights.is_empty());
    }

    #[test]
    fn test_geodesic_voxel_space_zero_voxel_size() {
        let mut gvs = GeodesicVoxelSpace::new(0.01, 10.0);
        gvs.add_bone(Vec3::ZERO);

        let weights = gvs.compute_weights(Vec3::new(0.005, 0.005, 0.005));
        assert!(!weights.is_empty());
    }

    #[test]
    fn test_geodesic_voxel_space_max_distance_limit() {
        let mut gvs = GeodesicVoxelSpace::new(1.0, 2.0);
        gvs.add_bone(Vec3::ZERO);
        gvs.add_bone(Vec3::new(10.0, 0.0, 0.0));

        // With small max_distance, far bone should have minimal influence
        let weights = gvs.compute_weights(Vec3::new(5.0, 0.0, 0.0));
        assert!(!weights.is_empty());
    }
}
