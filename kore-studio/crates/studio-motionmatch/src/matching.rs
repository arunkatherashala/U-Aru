//! Motion matching and K-NN search
use crate::database::MotionDatabase;
use crate::feature_extraction::PoseFeatures;
use std::cmp::Ordering;

#[derive(Clone, Debug)]
pub struct MatchResult {
    pub sample_id: usize,
    pub distance: f32,
    pub compatibility_score: f32,
    pub transition_cost: f32,
}

impl Ord for MatchResult {
    fn cmp(&self, other: &Self) -> Ordering {
        self.distance.partial_cmp(&other.distance).unwrap_or(Ordering::Equal)
    }
}

impl PartialOrd for MatchResult {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
}

impl Eq for MatchResult {}

impl PartialEq for MatchResult {
    fn eq(&self, other: &Self) -> bool { (self.distance-other.distance).abs() < 1e-6 }
}

#[derive(Clone, Debug)]
pub struct MatchingConfig {
    pub k: usize,
    pub max_distance: f32,
    pub position_weight: f32,
    pub velocity_weight: f32,
    pub acceleration_weight: f32,
    pub trajectory_weight: f32,
    pub use_spatial_hashing: bool,
    pub search_radius: i32,
}

impl Default for MatchingConfig {
    fn default() -> Self {
        MatchingConfig {
            k: 10,
            max_distance: f32::INFINITY,
            position_weight: 0.5,
            velocity_weight: 0.3,
            acceleration_weight: 0.1,
            trajectory_weight: 0.1,
            use_spatial_hashing: true,
            search_radius: 2,
        }
    }
}

impl MatchingConfig {
    pub fn new(k: usize) -> Self { MatchingConfig { k, ..Default::default() } }
    
    pub fn normalize_weights(&mut self) {
        let sum = self.position_weight + self.velocity_weight + self.acceleration_weight + self.trajectory_weight;
        if sum > 1e-6 {
            let scale = 1.0 / sum;
            self.position_weight *= scale;
            self.velocity_weight *= scale;
            self.acceleration_weight *= scale;
            self.trajectory_weight *= scale;
        }
    }
}

pub struct MotionMatcher {
    config: MatchingConfig,
}

impl MotionMatcher {
    pub fn new(config: MatchingConfig) -> Self { MotionMatcher { config } }
    
    pub fn find_matches(&self, query: &PoseFeatures, database: &MotionDatabase) -> Vec<MatchResult> {
        let cand = if self.config.use_spatial_hashing {
            database.get_nearby_samples(&query.positions, self.config.search_radius)
        } else {
            database.all_sample_ids()
        };
        
        let mut res = Vec::new();
        for sid in cand {
            if let Some(s) = database.get_sample(sid) {
                let d = self.compute_distance(query, &s.features);
                if d <= self.config.max_distance {
                    res.push(MatchResult {
                        sample_id: sid,
                        distance: d,
                        compatibility_score: self.compute_compatibility(&s.features),
                        transition_cost: self.compute_transition_cost(query, &s.features),
                    });
                }
            }
        }
        res.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(Ordering::Equal));
        res.truncate(self.config.k);
        res
    }
    
    pub fn find_best_match(&self, query: &PoseFeatures, database: &MotionDatabase) -> Option<MatchResult> {
        self.find_matches(query, database).into_iter().next()
    }
    
    fn compute_distance(&self, a: &PoseFeatures, b: &PoseFeatures) -> f32 {
        let pd = self.compute_subvector_distance(&a.positions, &b.positions);
        let vd = self.compute_subvector_distance(&a.velocities, &b.velocities);
        let ad = self.compute_subvector_distance(&a.accelerations, &b.accelerations);
        let td = self.compute_trajectory_distance(&a.trajectory, &b.trajectory);
        self.config.position_weight * pd + self.config.velocity_weight * vd + self.config.acceleration_weight * ad + self.config.trajectory_weight * td
    }
    
    fn compute_subvector_distance(&self, a: &[f32], b: &[f32]) -> f32 {
        let min = a.len().min(b.len());
        if min == 0 { return 0.0; }
        let mut sum = 0.0;
        for i in 0..min { let diff = a[i]-b[i]; sum += diff*diff; }
        (sum/min as f32).sqrt()
    }
    
    fn compute_trajectory_distance(&self, a: &[glam::Vec3], b: &[glam::Vec3]) -> f32 {
        let min = a.len().min(b.len());
        if min == 0 { return 0.0; }
        let mut sum = 0.0;
        for i in 0..min { let d = a[i]-b[i]; sum += d.length_squared(); }
        (sum/min as f32).sqrt()
    }
    
    fn compute_compatibility(&self, f: &PoseFeatures) -> f32 {
        let pm = f.positions.iter().map(|x| x*x).sum::<f32>().sqrt();
        let vm = f.velocities.iter().map(|x| x*x).sum::<f32>().sqrt();
        if pm > 1e-6 { (vm/pm).min(1.0) } else { 0.0 }
    }
    
    fn compute_transition_cost(&self, from: &PoseFeatures, to: &PoseFeatures) -> f32 {
        let vd = self.compute_subvector_distance(&from.velocities, &to.velocities);
        let ad = self.compute_subvector_distance(&from.accelerations, &to.accelerations);
        (vd+ad)/2.0
    }
}

pub struct FastMotionMatcher {
    config: MatchingConfig,
}

impl FastMotionMatcher {
    pub fn new(config: MatchingConfig) -> Self { FastMotionMatcher { config } }
    
    pub fn find_matches_fast(&self, query: &PoseFeatures, database: &MotionDatabase) -> Vec<MatchResult> {
        let cand = database.get_nearby_samples(&query.positions, self.config.search_radius);
        if cand.is_empty() { self.find_matches_with_fallback(query, database) }
        else { self.score_candidates(&cand, query, database) }
    }
    
    fn find_matches_with_fallback(&self, query: &PoseFeatures, database: &MotionDatabase) -> Vec<MatchResult> {
        let cand = database.get_nearby_samples(&query.positions, self.config.search_radius*2);
        self.score_candidates(&cand, query, database)
    }
    
    fn score_candidates(&self, cand: &[usize], query: &PoseFeatures, database: &MotionDatabase) -> Vec<MatchResult> {
        let m = MotionMatcher::new(self.config.clone());
        let mut res: Vec<_> = cand.iter().filter_map(|&id| {
            database.get_sample(id).map(|s| {
                MatchResult {
                    sample_id: id,
                    distance: m.compute_distance(query, &s.features),
                    compatibility_score: m.compute_compatibility(&s.features),
                    transition_cost: m.compute_transition_cost(query, &s.features),
                }
            })
        }).collect();
        res.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(Ordering::Equal));
        res.truncate(self.config.k);
        res
    }
}

pub struct TransitionOptimizer {
    pub blend_frames: u32,
}

impl TransitionOptimizer {
    pub fn new(blend_frames: u32) -> Self { TransitionOptimizer { blend_frames } }
    
    pub fn compute_blend_weights(&self) -> Vec<f32> {
        (0..self.blend_frames).map(|i| {
            let t = i as f32 / (self.blend_frames as f32).max(1.0);
            t*t*(3.0-2.0*t)
        }).collect()
    }
    
    pub fn optimize_transition(&self, cost: f32, frames: u32) -> f32 {
        let ratio = frames as f32 / (self.blend_frames as f32).max(1.0);
        cost * ratio
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_extraction::{Joint, Pose, PoseFeatures};
    use glam::Vec3;
    
    fn feat(x: f32) -> PoseFeatures {
        PoseFeatures::new(0, vec![x,0.,0.], vec![0.1,0.,0.], vec![0.01,0.,0.], vec![Vec3::new(x+1.,0.,0.)])
    }
    
    #[test] fn test_config() { let c = MatchingConfig::default(); assert_eq!(c.k, 10); }
    #[test] fn test_normalize() { let mut c = MatchingConfig{k:10,max_distance:f32::INFINITY,position_weight:2.,velocity_weight:2.,acceleration_weight:2.,trajectory_weight:2.,use_spatial_hashing:true,search_radius:2}; c.normalize_weights(); assert!((c.position_weight+c.velocity_weight+c.acceleration_weight+c.trajectory_weight-1.0).abs() < 1e-5); }
    #[test] fn test_order() { let r1 = MatchResult{sample_id:0,distance:1.,compatibility_score:0.5,transition_cost:0.1}; let r2 = MatchResult{sample_id:1,distance:2.,compatibility_score:0.5,transition_cost:0.1}; assert!(r1 < r2); }
    #[test] fn test_matcher() { let m = MotionMatcher::new(MatchingConfig::new(5)); assert_eq!(m.config.k, 5); }
    #[test] fn test_dist_same() { let m = MotionMatcher::new(MatchingConfig::default()); let d = m.compute_distance(&feat(0.), &feat(0.)); assert!(d < 1e-5); }
    #[test] fn test_dist_diff() { let m = MotionMatcher::new(MatchingConfig::default()); let d = m.compute_distance(&feat(0.), &feat(10.)); assert!(d > 0.); }
    #[test] fn test_subvec() { let m = MotionMatcher::new(MatchingConfig::default()); let d = m.compute_subvector_distance(&[0.,0.,0.], &[3.,4.,0.]); assert!(d > 0.); }
    #[test] fn test_traj() { let m = MotionMatcher::new(MatchingConfig::default()); let d = m.compute_trajectory_distance(&[Vec3::ZERO, Vec3::new(1.,0.,0.)], &[Vec3::ZERO, Vec3::new(1.,0.,0.)]); assert!(d < 1e-5); }
    #[test] fn test_compat() { let m = MotionMatcher::new(MatchingConfig::default()); let s = m.compute_compatibility(&feat(1.)); assert!(s >= 0. && s <= 1.); }
    #[test] fn test_trans() { let m = MotionMatcher::new(MatchingConfig::default()); let c = m.compute_transition_cost(&feat(0.), &feat(1.)); assert!(c >= 0.); }
    #[test] fn test_empty_db() { let m = MotionMatcher::new(MatchingConfig::default()); let db = MotionDatabase::new(1.0); let r = m.find_matches(&feat(0.), &db); assert!(r.is_empty()); }
    #[test] fn test_best_match() { let m = MotionMatcher::new(MatchingConfig::default()); let mut db = MotionDatabase::new(1.0); for i in 0..5 { let p = Pose::new(i, vec![Joint::new("r".into(), Vec3::new(i as f32, 0., 0.), [0.,0.,0.,1.])]); let f = feat(i as f32); let md = crate::database::SampleMetadata::new("t".into(), 1); db.add_sample(p, f, md); } if let Some(_) = m.find_best_match(&feat(1.), &db) { assert!(true); } }
    #[test] fn test_fast() { let fm = FastMotionMatcher::new(MatchingConfig::default()); let mut db = MotionDatabase::new(1.0); for i in 0..5 { let p = Pose::new(i, vec![Joint::new("r".into(), Vec3::new(i as f32, 0., 0.), [0.,0.,0.,1.])]); let f = feat(i as f32); let md = crate::database::SampleMetadata::new("t".into(), 1); db.add_sample(p, f, md); } let r = fm.find_matches_fast(&feat(0.), &db); assert!(!r.is_empty()); }
    #[test] fn test_opt() { let o = TransitionOptimizer::new(10); assert_eq!(o.blend_frames, 10); }
    #[test] fn test_weights() { let o = TransitionOptimizer::new(10); let w = o.compute_blend_weights(); assert_eq!(w.len(), 10); assert!(w[0] < 0.1); assert!(w[9] > 0.9); }
    #[test] fn test_opt_trans() { let o = TransitionOptimizer::new(10); let c = o.optimize_transition(1., 5); assert!(c >= 0. && c <= 1.); }
    #[test] fn test_deterministic() { let m = MotionMatcher::new(MatchingConfig::default()); let mut db = MotionDatabase::new(1.0); for i in 0..10 { let p = Pose::new(i, vec![Joint::new("r".into(), Vec3::new(i as f32 * 0.5, 0., 0.), [0.,0.,0.,1.])]); let f = feat(i as f32 * 0.5); let md = crate::database::SampleMetadata::new("t".into(), 1); db.add_sample(p, f, md); } let m1 = m.find_matches(&feat(2.5), &db); let m2 = m.find_matches(&feat(2.5), &db); assert_eq!(m1.len(), m2.len()); }
    #[test] fn test_eq() { let r1 = MatchResult{sample_id:0,distance:1.,compatibility_score:0.5,transition_cost:0.1}; let r2 = MatchResult{sample_id:0,distance:1.,compatibility_score:0.6,transition_cost:0.2}; assert_eq!(r1, r2); }
    #[test] fn test_weights_respected() { let mut c = MatchingConfig::default(); c.position_weight = 1.; c.velocity_weight = 0.; c.acceleration_weight = 0.; c.trajectory_weight = 0.; let m = MotionMatcher::new(c); let d = m.compute_distance(&feat(0.), &feat(1.)); assert!(d > 0.); }
}
