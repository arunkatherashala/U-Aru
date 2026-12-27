//! Motion database with spatial indexing
use crate::feature_extraction::{Pose, PoseFeatures};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct MotionSample {
    pub id: usize,
    pub pose: Pose,
    pub features: PoseFeatures,
    pub metadata: SampleMetadata,
}

#[derive(Clone, Debug, Default)]
pub struct SampleMetadata {
    pub source_file: String,
    pub take_number: u32,
    pub clip_name: String,
    pub actor_name: String,
}

impl SampleMetadata {
    pub fn new(source_file: String, take_number: u32) -> Self {
        SampleMetadata { source_file, take_number, clip_name: String::new(), actor_name: String::new() }
    }
}

#[derive(Clone, Debug, Default)]
struct GridCell {
    sample_ids: Vec<usize>,
}

pub struct MotionDatabase {
    samples: HashMap<usize, MotionSample>,
    sample_counter: usize,
    grid_size: f32,
    grid: HashMap<(i32, i32, i32), GridCell>,
}

impl MotionDatabase {
    pub fn new(grid_size: f32) -> Self {
        MotionDatabase { samples: HashMap::new(), sample_counter: 0, grid_size, grid: HashMap::new() }
    }
    
    pub fn add_sample(&mut self, pose: Pose, features: PoseFeatures, metadata: SampleMetadata) -> usize {
        let id = self.sample_counter;
        self.sample_counter += 1;
        let sample = MotionSample { id, pose, features: features.clone(), metadata };
        let key = self.compute_cell_key(&features.positions);
        self.grid.entry(key).or_insert_with(GridCell::default).sample_ids.push(id);
        self.samples.insert(id, sample);
        id
    }
    
    pub fn get_sample(&self, id: usize) -> Option<&MotionSample> { self.samples.get(&id) }
    pub fn num_samples(&self) -> usize { self.samples.len() }
    
    fn compute_cell_key(&self, positions: &[f32]) -> (i32, i32, i32) {
        if positions.len() < 3 { return (0, 0, 0); }
        ((positions[0]/self.grid_size) as i32, (positions[1]/self.grid_size) as i32, (positions[2]/self.grid_size) as i32)
    }
    
    pub fn get_nearby_samples(&self, positions: &[f32], search_radius: i32) -> Vec<usize> {
        let (cx, cy, cz) = self.compute_cell_key(positions);
        let mut candidates = Vec::new();
        for dx in -search_radius..=search_radius {
            for dy in -search_radius..=search_radius {
                for dz in -search_radius..=search_radius {
                    if let Some(cell) = self.grid.get(&(cx+dx, cy+dy, cz+dz)) {
                        candidates.extend_from_slice(&cell.sample_ids);
                    }
                }
            }
        }
        candidates
    }
    
    pub fn all_sample_ids(&self) -> Vec<usize> { self.samples.keys().copied().collect() }
    
    pub fn remove_sample(&mut self, id: usize) -> Option<MotionSample> {
        if let Some(sample) = self.samples.remove(&id) {
            let key = self.compute_cell_key(&sample.features.positions);
            if let Some(cell) = self.grid.get_mut(&key) { cell.sample_ids.retain(|&sid| sid != id); }
            Some(sample)
        } else { None }
    }
    
    pub fn clear(&mut self) { self.samples.clear(); self.grid.clear(); self.sample_counter = 0; }
    
    pub fn compress(&mut self, threshold: f32) -> usize {
        let ids: Vec<usize> = self.samples.keys().copied().collect();
        let mut removed = 0;
        for i in 0..ids.len() {
            if !self.samples.contains_key(&ids[i]) { continue; }
            let query_feat = self.samples[&ids[i]].features.clone();
            for j in (i+1)..ids.len() {
                if !self.samples.contains_key(&ids[j]) { continue; }
                let other_feat = &self.samples[&ids[j]].features;
                if compute_feature_distance(&query_feat.feature_vector, &other_feat.feature_vector) < threshold {
                    self.remove_sample(ids[j]);
                    removed += 1;
                }
            }
        }
        removed
    }
}

pub fn compute_feature_distance(a: &[f32], b: &[f32]) -> f32 {
    let min = a.len().min(b.len());
    let mut sum = 0.0;
    for i in 0..min { let diff = a[i]-b[i]; sum += diff*diff; }
    sum.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_extraction::{Joint, Pose, PoseFeatures};
    use glam::Vec3;
    
    fn sample(id: u32, x: f32) -> (Pose, PoseFeatures, SampleMetadata) {
        let j = Joint::new("r".into(), Vec3::new(x, 0., 0.), [0.,0.,0.,1.]);
        (Pose::new(id, vec![j]), PoseFeatures::new(id, vec![x,0.,0.], vec![], vec![], vec![]), SampleMetadata::new("t".into(), 1))
    }
    
    #[test] fn test_create() { let db = MotionDatabase::new(1.0); assert_eq!(db.num_samples(), 0); }
    #[test] fn test_add() { let mut db = MotionDatabase::new(1.0); let (p,f,m) = sample(0, 0.0); let id = db.add_sample(p,f,m); assert_eq!(id, 0); assert_eq!(db.num_samples(), 1); }
    #[test] fn test_get() { let mut db = MotionDatabase::new(1.0); let (p,f,m) = sample(0, 5.0); let id = db.add_sample(p,f,m); assert!(db.get_sample(id).is_some()); }
    #[test] fn test_multi() { let mut db = MotionDatabase::new(1.0); for i in 0..10 { let (p,f,m) = sample(i, i as f32); db.add_sample(p,f,m); } assert_eq!(db.num_samples(), 10); }
    #[test] fn test_remove() { let mut db = MotionDatabase::new(1.0); let (p,f,m) = sample(0, 0.0); let id = db.add_sample(p,f,m); db.remove_sample(id); assert_eq!(db.num_samples(), 0); }
    #[test] fn test_clear() { let mut db = MotionDatabase::new(1.0); for i in 0..5 { let (p,f,m) = sample(i, i as f32); db.add_sample(p,f,m); } db.clear(); assert_eq!(db.num_samples(), 0); }
    #[test] fn test_hash() { let db = MotionDatabase::new(1.0); let k = db.compute_cell_key(&[2.5,0.,0.]); assert_eq!(k, (2,0,0)); }
    #[test] fn test_nearby() { let mut db = MotionDatabase::new(1.0); for i in 0..5 { let (p,f,m) = sample(i, i as f32); db.add_sample(p,f,m); } let n = db.get_nearby_samples(&[2.5,0.,0.], 1); assert!(!n.is_empty()); }
    #[test] fn test_all_ids() { let mut db = MotionDatabase::new(1.0); for i in 0..5 { let (p,f,m) = sample(i, i as f32); db.add_sample(p,f,m); } assert_eq!(db.all_sample_ids().len(), 5); }
    #[test] fn test_dist() { assert!((compute_feature_distance(&[1.,2.,3.], &[1.,2.,3.]) - 0.0).abs() < 1e-5); }
    #[test] fn test_dist_diff() { let d = compute_feature_distance(&[0.,0.,0.], &[3.,4.,0.]); assert!((d-5.0).abs() < 1e-5); }
    #[test] fn test_compress() { let mut db = MotionDatabase::new(1.0); let (p1,f1,m1) = sample(0, 0.0); let (p2,f2,m2) = sample(1, 0.01); db.add_sample(p1,f1,m1); db.add_sample(p2,f2,m2); let r = db.compress(0.1); assert!(r > 0); }
    #[test] fn test_grid_res() { let db = MotionDatabase::new(10.0); let k1 = db.compute_cell_key(&[5.,5.,5.]); let k2 = db.compute_cell_key(&[14.9,14.9,14.9]); assert_eq!(k1, k2); }
    #[test] fn test_meta() { let m = SampleMetadata::new("w".into(), 5); assert_eq!(m.source_file, "w"); }
    #[test] fn test_isolation() { let mut db = MotionDatabase::new(1.0); let (p1,f1,m1) = sample(0, 0.0); let (p2,f2,m2) = sample(1, 10.0); db.add_sample(p1,f1,m1); db.add_sample(p2,f2,m2); let n = db.get_nearby_samples(&[0.,0.,0.], 0); assert_eq!(n.len(), 1); }
}
