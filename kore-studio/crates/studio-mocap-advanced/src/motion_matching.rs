//! Motion matching: feature extraction, nearest neighbor search, transition blending, and locomotion cycle detection.

use glam::Vec3;

/// Motion matching features extracted from a pose.
#[derive(Debug, Clone)]
pub struct MotionFeatures {
    /// Joint positions.
    pub positions: Vec<Vec3>,
    /// Joint velocities.
    pub velocities: Vec<Vec3>,
    /// Frame index in database.
    pub frame_idx: usize,
    /// Whether this is a locomotion cycle start.
    pub is_cycle_start: bool,
}

impl MotionFeatures {
    /// Create new motion features.
    pub fn new(positions: Vec<Vec3>, velocities: Vec<Vec3>, frame_idx: usize) -> Self {
        Self {
            positions,
            velocities,
            frame_idx,
            is_cycle_start: false,
        }
    }

    /// Calculate feature distance to another feature set (Euclidean).
    pub fn distance_to(&self, other: &MotionFeatures) -> f32 {
        if self.positions.len() != other.positions.len() {
            return f32::INFINITY;
        }

        let mut distance = 0.0;

        // Position distance
        for (pos1, pos2) in self.positions.iter().zip(&other.positions) {
            distance += (pos1 - pos2).length_squared();
        }

        // Velocity distance (weighted less)
        if self.velocities.len() == other.velocities.len() {
            for (vel1, vel2) in self.velocities.iter().zip(&other.velocities) {
                distance += (vel1 - vel2).length_squared() * 0.5;
            }
        }

        distance.sqrt()
    }

    /// Normalize features for distance metric.
    pub fn normalized_distance_to(&self, other: &MotionFeatures) -> f32 {
        if self.positions.len() != other.positions.len() {
            return f32::INFINITY;
        }

        let mut pos_distance = 0.0;
        let mut vel_distance = 0.0;
        let mut pos_count = 0;
        let mut vel_count = 0;

        for (pos1, pos2) in self.positions.iter().zip(&other.positions) {
            pos_distance += (pos1 - pos2).length_squared();
            pos_count += 1;
        }

        if pos_count > 0 {
            pos_distance /= pos_count as f32;
        }

        if self.velocities.len() == other.velocities.len() {
            for (vel1, vel2) in self.velocities.iter().zip(&other.velocities) {
                vel_distance += (vel1 - vel2).length_squared();
                vel_count += 1;
            }

            if vel_count > 0 {
                vel_distance /= vel_count as f32;
            }
        }

        (pos_distance + vel_distance * 0.5).sqrt()
    }
}

/// A matched motion candidate.
#[derive(Debug, Clone)]
pub struct MotionMatch {
    /// Frame index of match.
    pub frame_idx: usize,
    /// Distance to query.
    pub distance: f32,
    /// Features of the match.
    pub features: MotionFeatures,
}

/// Feature extractor for motion matching.
pub struct FeatureExtractor {
    /// Motion feature database.
    database: Vec<MotionFeatures>,
}

impl FeatureExtractor {
    /// Create a new feature extractor.
    pub fn new() -> Self {
        Self {
            database: Vec::new(),
        }
    }

    /// Add motion features to database.
    pub fn add_features(&mut self, features: MotionFeatures) {
        self.database.push(features);
    }

    /// Extract features from positions and velocities.
    pub fn extract(positions: &[Vec3], velocities: &[Vec3], frame_idx: usize) -> MotionFeatures {
        MotionFeatures::new(positions.to_vec(), velocities.to_vec(), frame_idx)
    }

    /// Get database size.
    pub fn database_size(&self) -> usize {
        self.database.len()
    }

    /// Get features by index.
    pub fn get_features(&self, idx: usize) -> Option<&MotionFeatures> {
        self.database.get(idx)
    }

    /// Find nearest neighbors in database.
    pub fn find_nearest_neighbors(
        &self,
        query: &MotionFeatures,
        k: usize,
    ) -> Vec<MotionMatch> {
        let mut matches = Vec::new();

        for features in &self.database {
            let distance = query.distance_to(features);
            matches.push(MotionMatch {
                frame_idx: features.frame_idx,
                distance,
                features: features.clone(),
            });
        }

        // Sort by distance and take top k
        matches.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap());
        matches.truncate(k);

        matches
    }

    /// Find nearest single match.
    pub fn find_nearest(&self, query: &MotionFeatures) -> Option<MotionMatch> {
        let mut best_match: Option<MotionMatch> = None;
        let mut best_distance = f32::INFINITY;

        for features in &self.database {
            let distance = query.distance_to(features);
            if distance < best_distance {
                best_distance = distance;
                best_match = Some(MotionMatch {
                    frame_idx: features.frame_idx,
                    distance,
                    features: features.clone(),
                });
            }
        }

        best_match
    }

    /// Query database with normalized distance.
    pub fn query_normalized(&self, query: &MotionFeatures, k: usize) -> Vec<MotionMatch> {
        let mut matches = Vec::new();

        for features in &self.database {
            let distance = query.normalized_distance_to(features);
            matches.push(MotionMatch {
                frame_idx: features.frame_idx,
                distance,
                features: features.clone(),
            });
        }

        matches.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap());
        matches.truncate(k);

        matches
    }

    /// Clear database.
    pub fn clear(&mut self) {
        self.database.clear();
    }
}

impl Default for FeatureExtractor {
    fn default() -> Self {
        Self::new()
    }
}

/// Transition blender for smooth motion transitions.
pub struct TransitionBlender {
    /// Blend window size in frames.
    window_size: usize,
}

impl TransitionBlender {
    /// Create a new transition blender.
    pub fn new(window_size: usize) -> Self {
        Self { window_size }
    }

    /// Blend between two motion sequences.
    pub fn blend(&self, from: &[Vec3], to: &[Vec3]) -> Vec<Vec3> {
        let blend_frames = self.window_size.min(from.len()).min(to.len());
        if blend_frames == 0 {
            return to.to_vec();
        }

        let mut result = to.to_vec();

        for i in 0..blend_frames {
            let t = i as f32 / blend_frames as f32;
            let from_idx = from.len().saturating_sub(blend_frames - i);

            if from_idx < from.len() && i < to.len() {
                result[i] = from[from_idx].lerp(to[i], t);
            }
        }

        result
    }

    /// Blend with Hermite interpolation for smooth curves.
    pub fn blend_hermite(&self, from: &[Vec3], to: &[Vec3]) -> Vec<Vec3> {
        let blend_frames = self.window_size.min(from.len()).min(to.len());
        if blend_frames == 0 {
            return to.to_vec();
        }

        let mut result = to.to_vec();

        for i in 0..blend_frames {
            let t = i as f32 / blend_frames as f32;
            let t2 = t * t;
            let t3 = t2 * t;

            // Hermite basis functions
            let h0 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h1 = -2.0 * t3 + 3.0 * t2;

            let from_idx = from.len().saturating_sub(blend_frames - i);

            if from_idx < from.len() && i < to.len() {
                result[i] = from[from_idx] * h0 + to[i] * h1;
            }
        }

        result
    }
}

/// Locomotion cycle detector.
pub struct LocomotionCycleDetector {
    /// Window size for cycle detection.
    window_size: usize,
    /// Similarity threshold for cycle detection.
    threshold: f32,
}

impl LocomotionCycleDetector {
    /// Create a new locomotion cycle detector.
    pub fn new(window_size: usize, threshold: f32) -> Self {
        Self {
            window_size,
            threshold,
        }
    }

    /// Detect locomotion cycles in a motion sequence.
    pub fn detect_cycles(&self, positions: &[Vec<Vec3>]) -> Vec<usize> {
        if positions.len() < self.window_size {
            return Vec::new();
        }

        let mut cycles = Vec::new();

        for start_idx in 0..positions.len().saturating_sub(self.window_size) {
            let start_window = &positions[start_idx];

            for end_idx in (start_idx + self.window_size)..positions.len() {
                let end_window = &positions[end_idx];

                if self.is_similar(start_window, end_window) {
                    cycles.push(start_idx);
                    break;
                }
            }
        }

        cycles
    }

    fn is_similar(&self, window1: &[Vec3], window2: &[Vec3]) -> bool {
        if window1.len() != window2.len() {
            return false;
        }

        let mut distance = 0.0;

        for (pos1, pos2) in window1.iter().zip(window2) {
            distance += (pos1 - pos2).length_squared();
        }

        distance = (distance / window1.len() as f32).sqrt();
        distance < self.threshold
    }

    /// Find gait cycle period.
    pub fn find_gait_period(&self, positions: &[Vec3]) -> Option<usize> {
        if positions.len() < self.window_size * 2 {
            return None;
        }

        // Look for periodic pattern in vertical position (up-down motion)
        let mut y_values = Vec::new();
        for pos in positions {
            y_values.push(pos.y);
        }

        // Find peaks and valleys in Y position
        let mut peaks = Vec::new();
        for i in 1..y_values.len() - 1 {
            if y_values[i] > y_values[i - 1] && y_values[i] > y_values[i + 1] {
                peaks.push(i);
            }
        }

        if peaks.len() < 2 {
            return None;
        }

        // Average distance between peaks
        let mut period_sum = 0;
        for i in 1..peaks.len() {
            period_sum += peaks[i] - peaks[i - 1];
        }

        let period = period_sum / (peaks.len() - 1);
        if period > 0 {
            Some(period)
        } else {
            None
        }
    }
}

/// Motion matcher for finding similar poses in a database.
pub struct MotionMatcher {
    /// Feature extractor.
    extractor: FeatureExtractor,
    /// Transition blender.
    blender: TransitionBlender,
    /// Locomotion cycle detector.
    cycle_detector: LocomotionCycleDetector,
}

impl MotionMatcher {
    /// Create a new motion matcher.
    pub fn new(blend_window: usize, cycle_window: usize) -> Self {
        Self {
            extractor: FeatureExtractor::new(),
            blender: TransitionBlender::new(blend_window),
            cycle_detector: LocomotionCycleDetector::new(cycle_window, 0.1),
        }
    }

    /// Add motion to database.
    pub fn add_motion(&mut self, features: MotionFeatures) {
        self.extractor.add_features(features);
    }

    /// Find similar poses.
    pub fn find_similar(&self, query: &MotionFeatures, k: usize) -> Vec<MotionMatch> {
        self.extractor.find_nearest_neighbors(query, k)
    }

    /// Find best match.
    pub fn find_best_match(&self, query: &MotionFeatures) -> Option<MotionMatch> {
        self.extractor.find_nearest(query)
    }

    /// Blend motions.
    pub fn blend_transitions(&self, from: &[Vec3], to: &[Vec3]) -> Vec<Vec3> {
        self.blender.blend(from, to)
    }

    /// Detect gait cycles.
    pub fn detect_gait_cycles(&self, positions: &[Vec3]) -> Option<usize> {
        self.cycle_detector.find_gait_period(positions)
    }

    /// Get database size.
    pub fn database_size(&self) -> usize {
        self.extractor.database_size()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_simple_features() -> MotionFeatures {
        let positions = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)];
        let velocities = vec![Vec3::new(0.1, 0.0, 0.0), Vec3::new(0.1, 0.0, 0.0)];
        MotionFeatures::new(positions, velocities, 0)
    }

    #[test]
    fn test_motion_features_creation() {
        let features = create_simple_features();
        assert_eq!(features.positions.len(), 2);
        assert_eq!(features.velocities.len(), 2);
        assert_eq!(features.frame_idx, 0);
        assert!(!features.is_cycle_start);
    }

    #[test]
    fn test_motion_features_distance() {
        let features1 = create_simple_features();
        let features2 = create_simple_features();

        let distance = features1.distance_to(&features2);
        assert!(distance.is_finite());
    }

    #[test]
    fn test_motion_features_distance_different_positions() {
        let positions1 = vec![Vec3::new(0.0, 0.0, 0.0)];
        let positions2 = vec![Vec3::new(1.0, 0.0, 0.0)];
        let velocities = vec![Vec3::ZERO];

        let features1 = MotionFeatures::new(positions1, velocities.clone(), 0);
        let features2 = MotionFeatures::new(positions2, velocities, 0);

        let distance = features1.distance_to(&features2);
        assert!(distance > 0.0);
    }

    #[test]
    fn test_motion_features_distance_mismatched_len() {
        let features1 = MotionFeatures::new(vec![Vec3::ZERO], vec![Vec3::ZERO], 0);
        let features2 = MotionFeatures::new(
            vec![Vec3::ZERO, Vec3::ZERO],
            vec![Vec3::ZERO, Vec3::ZERO],
            0,
        );

        let distance = features1.distance_to(&features2);
        assert_eq!(distance, f32::INFINITY);
    }

    #[test]
    fn test_motion_features_normalized_distance() {
        let features1 = create_simple_features();
        let features2 = create_simple_features();

        let distance = features1.normalized_distance_to(&features2);
        assert!(distance.is_finite());
    }

    #[test]
    fn test_feature_extractor_creation() {
        let _extractor = FeatureExtractor::new();
    }

    #[test]
    fn test_feature_extractor_add_features() {
        let mut extractor = FeatureExtractor::new();
        let features = create_simple_features();

        extractor.add_features(features);
        assert_eq!(extractor.database_size(), 1);
    }

    #[test]
    fn test_feature_extractor_multiple_features() {
        let mut extractor = FeatureExtractor::new();

        for i in 0..5 {
            let positions = vec![Vec3::new(i as f32, 0.0, 0.0)];
            let velocities = vec![Vec3::new(1.0, 0.0, 0.0)];
            let features = MotionFeatures::new(positions, velocities, i);
            extractor.add_features(features);
        }

        assert_eq!(extractor.database_size(), 5);
    }

    #[test]
    fn test_feature_extractor_find_nearest() {
        let mut extractor = FeatureExtractor::new();

        for i in 0..5 {
            let positions = vec![Vec3::new(i as f32, 0.0, 0.0)];
            let velocities = vec![Vec3::new(1.0, 0.0, 0.0)];
            let features = MotionFeatures::new(positions, velocities, i);
            extractor.add_features(features);
        }

        let query = MotionFeatures::new(
            vec![Vec3::new(2.5, 0.0, 0.0)],
            vec![Vec3::new(1.0, 0.0, 0.0)],
            0,
        );

        let best = extractor.find_nearest(&query);
        assert!(best.is_some());
    }

    #[test]
    fn test_feature_extractor_find_nearest_neighbors() {
        let mut extractor = FeatureExtractor::new();

        for i in 0..10 {
            let positions = vec![Vec3::new(i as f32, 0.0, 0.0)];
            let velocities = vec![Vec3::new(1.0, 0.0, 0.0)];
            let features = MotionFeatures::new(positions, velocities, i);
            extractor.add_features(features);
        }

        let query = MotionFeatures::new(
            vec![Vec3::new(5.0, 0.0, 0.0)],
            vec![Vec3::new(1.0, 0.0, 0.0)],
            0,
        );

        let neighbors = extractor.find_nearest_neighbors(&query, 3);
        assert_eq!(neighbors.len(), 3);
    }

    #[test]
    fn test_feature_extractor_clear() {
        let mut extractor = FeatureExtractor::new();
        extractor.add_features(create_simple_features());
        assert_eq!(extractor.database_size(), 1);

        extractor.clear();
        assert_eq!(extractor.database_size(), 0);
    }

    #[test]
    fn test_transition_blender_creation() {
        let _blender = TransitionBlender::new(5);
    }

    #[test]
    fn test_transition_blender_blend() {
        let blender = TransitionBlender::new(5);

        let from = vec![Vec3::new(0.0, 0.0, 0.0); 10];
        let to = vec![Vec3::new(1.0, 0.0, 0.0); 10];

        let blended = blender.blend(&from, &to);
        assert_eq!(blended.len(), 10);

        for pos in blended.iter() {
            assert!(pos.is_finite());
        }
    }

    #[test]
    fn test_transition_blender_blend_hermite() {
        let blender = TransitionBlender::new(5);

        let from = vec![Vec3::new(0.0, 0.0, 0.0); 10];
        let to = vec![Vec3::new(1.0, 0.0, 0.0); 10];

        let blended = blender.blend_hermite(&from, &to);
        assert_eq!(blended.len(), 10);

        for pos in blended.iter() {
            assert!(pos.is_finite());
        }
    }

    #[test]
    fn test_locomotion_cycle_detector_creation() {
        let _detector = LocomotionCycleDetector::new(5, 0.1);
    }

    #[test]
    fn test_locomotion_cycle_detector_find_gait_period() {
        let detector = LocomotionCycleDetector::new(5, 0.1);

        // Create periodic motion (up and down)
        let mut positions = Vec::new();
        for i in 0..20 {
            let y = ((i as f32 * std::f32::consts::PI / 5.0).sin()).abs();
            positions.push(Vec3::new(0.0, y, 0.0));
        }

        let period = detector.find_gait_period(&positions);
        assert!(period.is_some());
    }

    #[test]
    fn test_motion_matcher_creation() {
        let _matcher = MotionMatcher::new(5, 10);
    }

    #[test]
    fn test_motion_matcher_add_motion() {
        let mut matcher = MotionMatcher::new(5, 10);
        let features = create_simple_features();

        matcher.add_motion(features);
        assert_eq!(matcher.database_size(), 1);
    }

    #[test]
    fn test_motion_matcher_find_similar() {
        let mut matcher = MotionMatcher::new(5, 10);

        for i in 0..5 {
            let positions = vec![Vec3::new(i as f32, 0.0, 0.0)];
            let velocities = vec![Vec3::new(1.0, 0.0, 0.0)];
            let features = MotionFeatures::new(positions, velocities, i);
            matcher.add_motion(features);
        }

        let query = MotionFeatures::new(
            vec![Vec3::new(2.5, 0.0, 0.0)],
            vec![Vec3::new(1.0, 0.0, 0.0)],
            0,
        );

        let similar = matcher.find_similar(&query, 2);
        assert_eq!(similar.len(), 2);
    }

    #[test]
    fn test_motion_matcher_find_best_match() {
        let mut matcher = MotionMatcher::new(5, 10);

        for i in 0..5 {
            let positions = vec![Vec3::new(i as f32, 0.0, 0.0)];
            let velocities = vec![Vec3::new(1.0, 0.0, 0.0)];
            let features = MotionFeatures::new(positions, velocities, i);
            matcher.add_motion(features);
        }

        let query = MotionFeatures::new(
            vec![Vec3::new(2.0, 0.0, 0.0)],
            vec![Vec3::new(1.0, 0.0, 0.0)],
            0,
        );

        let best = matcher.find_best_match(&query);
        assert!(best.is_some());
    }

    #[test]
    fn test_motion_matcher_blend_transitions() {
        let matcher = MotionMatcher::new(5, 10);

        let from = vec![Vec3::new(0.0, 0.0, 0.0); 10];
        let to = vec![Vec3::new(1.0, 0.0, 0.0); 10];

        let blended = matcher.blend_transitions(&from, &to);
        assert_eq!(blended.len(), 10);
    }

    #[test]
    fn test_motion_matcher_detect_gait_cycles() {
        let matcher = MotionMatcher::new(5, 10);

        // Create periodic motion
        let mut positions = Vec::new();
        for i in 0..20 {
            let y = ((i as f32 * std::f32::consts::PI / 5.0).sin()).abs();
            positions.push(Vec3::new(0.0, y, 0.0));
        }

        let period = matcher.detect_gait_cycles(&positions);
        assert!(period.is_some());
    }

    #[test]
    fn test_motion_match_creation() {
        let features = create_simple_features();
        let matcher = MotionMatch {
            frame_idx: 0,
            distance: 0.5,
            features,
        };

        assert_eq!(matcher.frame_idx, 0);
        assert!((matcher.distance - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_feature_extractor_default() {
        let _extractor = FeatureExtractor::default();
    }
}
