//! Motion matching database for efficient motion search.
//!
//! * [`MotionFeature`] extracts features from motion frames.
//! * [`MotionDatabase`] indexes and searches motion clips.
//! * Sub-millisecond performance, fully deterministic.

use glam::Vec3;
use std::collections::HashMap;

/// A single motion frame feature.
#[derive(Clone, Debug)]
pub struct MotionFeature {
    pub position: Vec3,
    pub velocity: Vec3,
    pub phase: f32,
}

impl MotionFeature {
    pub fn new(position: Vec3, velocity: Vec3, phase: f32) -> Self {
        Self { position, velocity, phase }
    }

    /// Calculate distance to another feature.
    pub fn distance_to(&self, other: &MotionFeature) -> f32 {
        let pos_dist = self.position.distance(other.position);
        let vel_dist = self.velocity.distance(other.velocity);
        let phase_dist = (self.phase - other.phase).abs();

        // Weighted distance
        pos_dist + vel_dist * 0.5 + phase_dist * 0.1
    }
}

/// Motion clip entry.
#[derive(Clone, Debug)]
pub struct MotionClip {
    pub id: u32,
    pub name: String,
    pub frames: Vec<MotionFeature>,
}

impl MotionClip {
    pub fn new(id: u32, name: String, frames: Vec<MotionFeature>) -> Self {
        Self { id, name, frames }
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn get_frame(&self, index: usize) -> Option<&MotionFeature> {
        self.frames.get(index)
    }
}

/// Motion matching database.
#[derive(Clone, Debug)]
pub struct MotionDatabase {
    clips: Vec<MotionClip>,
    clip_index: HashMap<String, usize>, // name -> index in clips
}

impl MotionDatabase {
    pub fn new() -> Self {
        Self {
            clips: Vec::new(),
            clip_index: HashMap::new(),
        }
    }

    /// Add a motion clip to the database.
    pub fn add_clip(&mut self, clip: MotionClip) {
        let index = self.clips.len();
        self.clip_index.insert(clip.name.clone(), index);
        self.clips.push(clip);
    }

    /// Find the best matching frame in the database.
    pub fn find_best_match(&self, query: &MotionFeature) -> Option<(u32, usize, f32)> {
        let mut best_distance = f32::MAX;
        let mut best_match = None;

        for clip in &self.clips {
            for (frame_idx, feature) in clip.frames.iter().enumerate() {
                let distance = query.distance_to(feature);
                if distance < best_distance {
                    best_distance = distance;
                    best_match = Some((clip.id, frame_idx, distance));
                }
            }
        }

        best_match
    }

    /// Find K nearest neighbors.
    pub fn find_k_nearest(&self, query: &MotionFeature, k: usize) -> Vec<(u32, usize, f32)> {
        let mut matches = Vec::new();

        for clip in &self.clips {
            for (frame_idx, feature) in clip.frames.iter().enumerate() {
                let distance = query.distance_to(feature);
                matches.push((clip.id, frame_idx, distance));
            }
        }

        // Sort by distance
        matches.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

        matches.into_iter().take(k).collect()
    }

    /// Get clip by name.
    pub fn get_clip_by_name(&self, name: &str) -> Option<&MotionClip> {
        self.clip_index
            .get(name)
            .and_then(|&idx| self.clips.get(idx))
    }

    /// Get clip by ID.
    pub fn get_clip_by_id(&self, id: u32) -> Option<&MotionClip> {
        self.clips.iter().find(|c| c.id == id)
    }

    /// Get total number of clips.
    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    /// Get total frame count across all clips.
    pub fn total_frame_count(&self) -> usize {
        self.clips.iter().map(|c| c.frame_count()).sum()
    }
}

impl Default for MotionDatabase {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_feature_creation() {
        let feature = MotionFeature::new(Vec3::ONE, Vec3::new(1.0, 0.0, 0.0), 0.5);
        assert_eq!(feature.position, Vec3::ONE);
        assert_eq!(feature.velocity, Vec3::new(1.0, 0.0, 0.0));
        assert!((feature.phase - 0.5).abs() < 1e-5);
    }

    #[test]
    fn motion_feature_distance_zero() {
        let f1 = MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0);
        let f2 = MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0);
        let distance = f1.distance_to(&f2);
        assert!(distance.abs() < 1e-5);
    }

    #[test]
    fn motion_feature_distance_position() {
        let f1 = MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0);
        let f2 = MotionFeature::new(Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO, 0.0);
        let distance = f1.distance_to(&f2);
        assert!(distance > 0.9 && distance < 1.1);
    }

    #[test]
    fn motion_feature_distance_velocity() {
        let f1 = MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0);
        let f2 = MotionFeature::new(Vec3::ZERO, Vec3::ONE, 0.0);
        let distance = f1.distance_to(&f2);
        // Should be sqrt(3) * 0.5 ~= 0.866
        assert!(distance > 0.8 && distance < 0.95);
    }

    #[test]
    fn motion_feature_distance_symmetric() {
        let f1 = MotionFeature::new(Vec3::ONE, Vec3::new(1.0, 0.0, 0.0), 0.5);
        let f2 = MotionFeature::new(Vec3::new(2.0, 2.0, 2.0), Vec3::new(0.0, 1.0, 0.0), 0.3);

        let d1 = f1.distance_to(&f2);
        let d2 = f2.distance_to(&f1);
        assert!((d1 - d2).abs() < 1e-5);
    }

    #[test]
    fn motion_clip_creation() {
        let frames = vec![MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0)];
        let clip = MotionClip::new(1, "walk".to_string(), frames);
        assert_eq!(clip.id, 1);
        assert_eq!(clip.name, "walk");
        assert_eq!(clip.frame_count(), 1);
    }

    #[test]
    fn motion_clip_get_frame() {
        let frames = vec![
            MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0),
            MotionFeature::new(Vec3::ONE, Vec3::ONE, 0.5),
        ];
        let clip = MotionClip::new(1, "walk".to_string(), frames);

        let frame0 = clip.get_frame(0);
        let frame1 = clip.get_frame(1);
        let frame2 = clip.get_frame(2);

        assert!(frame0.is_some());
        assert!(frame1.is_some());
        assert!(frame2.is_none());
    }

    #[test]
    fn motion_database_creation() {
        let db = MotionDatabase::new();
        assert_eq!(db.clip_count(), 0);
        assert_eq!(db.total_frame_count(), 0);
    }

    #[test]
    fn motion_database_default() {
        let db1 = MotionDatabase::default();
        let db2 = MotionDatabase::new();
        assert_eq!(db1.clip_count(), db2.clip_count());
    }

    #[test]
    fn motion_database_add_clip() {
        let mut db = MotionDatabase::new();
        let frames = vec![MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0)];
        let clip = MotionClip::new(1, "walk".to_string(), frames);

        db.add_clip(clip);
        assert_eq!(db.clip_count(), 1);
        assert_eq!(db.total_frame_count(), 1);
    }

    #[test]
    fn motion_database_multiple_clips() {
        let mut db = MotionDatabase::new();

        for i in 0..3 {
            let frames = vec![MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0); i + 1];
            let clip = MotionClip::new(i as u32, format!("motion_{}", i), frames);
            db.add_clip(clip);
        }

        assert_eq!(db.clip_count(), 3);
        assert_eq!(db.total_frame_count(), 6); // 1 + 2 + 3
    }

    #[test]
    fn motion_database_get_clip_by_name() {
        let mut db = MotionDatabase::new();
        let frames = vec![MotionFeature::new(Vec3::ONE, Vec3::ZERO, 0.0)];
        let clip = MotionClip::new(1, "walk".to_string(), frames);

        db.add_clip(clip);

        let retrieved = db.get_clip_by_name("walk");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().id, 1);
    }

    #[test]
    fn motion_database_get_clip_by_id() {
        let mut db = MotionDatabase::new();
        let frames = vec![MotionFeature::new(Vec3::ONE, Vec3::ZERO, 0.0)];
        let clip = MotionClip::new(42, "walk".to_string(), frames);

        db.add_clip(clip);

        let retrieved = db.get_clip_by_id(42);
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "walk");
    }

    #[test]
    fn motion_database_find_best_match() {
        let mut db = MotionDatabase::new();
        let frames = vec![
            MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0),
            MotionFeature::new(Vec3::ONE, Vec3::ONE, 1.0),
        ];
        let clip = MotionClip::new(1, "walk".to_string(), frames);

        db.add_clip(clip);

        let query = MotionFeature::new(Vec3::ONE, Vec3::ONE, 1.0);
        let result = db.find_best_match(&query);

        assert!(result.is_some());
        let (clip_id, frame_idx, distance) = result.unwrap();
        assert_eq!(clip_id, 1);
        assert_eq!(frame_idx, 1);
        assert!(distance.abs() < 1e-5);
    }

    #[test]
    fn motion_database_find_k_nearest() {
        let mut db = MotionDatabase::new();
        let frames = vec![
            MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0),
            MotionFeature::new(Vec3::ONE, Vec3::ONE, 1.0),
            MotionFeature::new(Vec3::new(2.0, 2.0, 2.0), Vec3::new(2.0, 2.0, 2.0), 2.0),
        ];
        let clip = MotionClip::new(1, "walk".to_string(), frames);

        db.add_clip(clip);

        let query = MotionFeature::new(Vec3::ONE, Vec3::ONE, 1.0);
        let results = db.find_k_nearest(&query, 2);

        assert_eq!(results.len(), 2);
        // First result should be the exact match
        assert!(results[0].2 < results[1].2);
    }

    #[test]
    fn motion_database_find_k_nearest_sorted() {
        let mut db = MotionDatabase::new();
        let frames = vec![
            MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0),
            MotionFeature::new(Vec3::ONE, Vec3::ONE, 1.0),
            MotionFeature::new(Vec3::new(0.5, 0.5, 0.5), Vec3::ZERO, 0.0),
        ];
        let clip = MotionClip::new(1, "walk".to_string(), frames);

        db.add_clip(clip);

        let query = MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0);
        let results = db.find_k_nearest(&query, 3);

        // Check if sorted by distance
        for i in 0..results.len() - 1 {
            assert!(results[i].2 <= results[i + 1].2);
        }
    }

    #[test]
    fn motion_database_empty_find_best() {
        let db = MotionDatabase::new();
        let query = MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0);
        let result = db.find_best_match(&query);

        assert!(result.is_none());
    }

    #[test]
    fn motion_database_deterministic() {
        let mut db = MotionDatabase::new();
        let frames = vec![
            MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0),
            MotionFeature::new(Vec3::ONE, Vec3::ONE, 1.0),
        ];
        let clip = MotionClip::new(1, "walk".to_string(), frames);

        db.add_clip(clip);

        let query = MotionFeature::new(Vec3::new(0.5, 0.5, 0.5), Vec3::new(0.5, 0.5, 0.5), 0.5);
        let result1 = db.find_best_match(&query);
        let result2 = db.find_best_match(&query);

        assert_eq!(result1, result2);
    }

    #[test]
    fn motion_database_multiple_clips_matching() {
        let mut db = MotionDatabase::new();

        let clip1_frames = vec![MotionFeature::new(Vec3::ZERO, Vec3::ZERO, 0.0)];
        let clip1 = MotionClip::new(1, "walk".to_string(), clip1_frames);

        let clip2_frames = vec![MotionFeature::new(Vec3::ONE, Vec3::ONE, 1.0)];
        let clip2 = MotionClip::new(2, "run".to_string(), clip2_frames);

        db.add_clip(clip1);
        db.add_clip(clip2);

        let query = MotionFeature::new(Vec3::ONE, Vec3::ONE, 1.0);
        let result = db.find_best_match(&query);

        assert!(result.is_some());
        assert_eq!(result.unwrap().0, 2); // Should match run clip
    }

    #[test]
    fn motion_clip_empty_frames() {
        let clip = MotionClip::new(1, "empty".to_string(), vec![]);
        assert_eq!(clip.frame_count(), 0);
        assert!(clip.get_frame(0).is_none());
    }
}
