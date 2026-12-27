//! Motion feature extraction for pose matching
//!
//! Extracts joint positions, velocities, accelerations, and trajectory predictions
//! from motion capture data for efficient similarity matching.

use glam::Vec3;
use std::collections::VecDeque;

/// A single joint in the motion hierarchy
#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    pub name: String,
    pub position: Vec3,
    pub rotation: [f32; 4], // quaternion [x, y, z, w]
}

impl Joint {
    pub fn new(name: String, position: Vec3, rotation: [f32; 4]) -> Self {
        Joint {
            name,
            position,
            rotation,
        }
    }

    /// Normalize quaternion to unit length
    pub fn normalize_rotation(&mut self) {
        let [x, y, z, w] = self.rotation;
        let len = (x * x + y * y + z * z + w * w).sqrt();
        if len > 1e-6 {
            let inv_len = 1.0 / len;
            self.rotation = [x * inv_len, y * inv_len, z * inv_len, w * inv_len];
        }
    }
}

/// A pose at a single frame
#[derive(Clone, Debug)]
pub struct Pose {
    pub frame: u32,
    pub joints: Vec<Joint>,
}

impl Pose {
    pub fn new(frame: u32, joints: Vec<Joint>) -> Self {
        Pose { frame, joints }
    }

    pub fn num_joints(&self) -> usize {
        self.joints.len()
    }

    pub fn get_joint(&self, idx: usize) -> Option<&Joint> {
        self.joints.get(idx)
    }
}

/// Extracted features for a pose for fast matching
#[derive(Clone, Debug)]
pub struct PoseFeatures {
    pub frame: u32,
    /// Flattened joint positions [x, y, z, x, y, z, ...]
    pub positions: Vec<f32>,
    /// Flattened joint velocities (normalized by time delta)
    pub velocities: Vec<f32>,
    /// Flattened joint accelerations
    pub accelerations: Vec<f32>,
    /// Root trajectory prediction (5 frames ahead)
    pub trajectory: Vec<Vec3>,
    /// Feature vector for fast distance computation
    pub feature_vector: Vec<f32>,
}

impl PoseFeatures {
    pub fn new(
        frame: u32,
        positions: Vec<f32>,
        velocities: Vec<f32>,
        accelerations: Vec<f32>,
        trajectory: Vec<Vec3>,
    ) -> Self {
        let mut feature_vector = positions.clone();
        feature_vector.extend_from_slice(&velocities);
        feature_vector.extend_from_slice(&accelerations);
        for point in &trajectory {
            feature_vector.push(point.x);
            feature_vector.push(point.y);
            feature_vector.push(point.z);
        }

        PoseFeatures {
            frame,
            positions,
            velocities,
            accelerations,
            trajectory,
            feature_vector,
        }
    }

    pub fn magnitude(&self) -> f32 {
        self.feature_vector
            .iter()
            .map(|x| x * x)
            .sum::<f32>()
            .sqrt()
    }

    pub fn normalized(&self) -> Vec<f32> {
        let mag = self.magnitude();
        if mag > 1e-6 {
            self.feature_vector.iter().map(|x| x / mag).collect()
        } else {
            self.feature_vector.clone()
        }
    }
}

/// Feature extractor for motion poses
pub struct FeatureExtractor {
    max_history: usize,
    trajectory_frames: usize,
}

impl FeatureExtractor {
    pub fn new(max_history: usize, trajectory_frames: usize) -> Self {
        FeatureExtractor {
            max_history,
            trajectory_frames,
        }
    }

    /// Extract features from current pose and history
    pub fn extract(&self, current: &Pose, history: &VecDeque<Pose>) -> PoseFeatures {
        let positions = self.extract_positions(current);
        let velocities = self.extract_velocities(current, history);
        let accelerations = self.extract_accelerations(current, history);
        let trajectory = self.predict_trajectory(current, history);

        PoseFeatures::new(current.frame, positions, velocities, accelerations, trajectory)
    }

    /// Extract joint positions
    fn extract_positions(&self, pose: &Pose) -> Vec<f32> {
        let mut positions = Vec::new();
        for joint in &pose.joints {
            positions.push(joint.position.x);
            positions.push(joint.position.y);
            positions.push(joint.position.z);
        }
        positions
    }

    /// Extract joint velocities from history
    fn extract_velocities(&self, current: &Pose, history: &VecDeque<Pose>) -> Vec<f32> {
        let mut velocities = Vec::new();

        if history.is_empty() {
            // No history, all velocities are zero
            for _ in &current.joints {
                velocities.extend_from_slice(&[0.0, 0.0, 0.0]);
            }
            return velocities;
        }

        let prev = &history[0];
        let time_delta = (current.frame as f32 - prev.frame as f32).max(1.0);

        for (curr_joint, prev_joint) in current.joints.iter().zip(prev.joints.iter()) {
            let vel = (curr_joint.position - prev_joint.position) / time_delta;
            velocities.push(vel.x);
            velocities.push(vel.y);
            velocities.push(vel.z);
        }
        velocities
    }

    /// Extract joint accelerations from history
    fn extract_accelerations(&self, current: &Pose, history: &VecDeque<Pose>) -> Vec<f32> {
        let mut accelerations = Vec::new();

        if history.len() < 2 {
            for _ in &current.joints {
                accelerations.extend_from_slice(&[0.0, 0.0, 0.0]);
            }
            return accelerations;
        }

        let prev1 = &history[0];
        let prev2 = &history[1];
        let dt1 = (current.frame as f32 - prev1.frame as f32).max(1.0);
        let dt2 = (prev1.frame as f32 - prev2.frame as f32).max(1.0);

        for (curr, prev1_joint) in current.joints.iter().zip(prev1.joints.iter()) {
            let vel1 = (curr.position - prev1_joint.position) / dt1;
            let vel2 = (prev1_joint.position - prev2.joints[0].position) / dt2;
            let acc = (vel1 - vel2) / ((dt1 + dt2) / 2.0);
            accelerations.push(acc.x);
            accelerations.push(acc.y);
            accelerations.push(acc.z);
        }
        accelerations
    }

    /// Predict future root trajectory
    fn predict_trajectory(&self, pose: &Pose, history: &VecDeque<Pose>) -> Vec<Vec3> {
        let mut trajectory = Vec::new();

        if pose.joints.is_empty() {
            return trajectory;
        }

        let root_pos = pose.joints[0].position;

        if history.is_empty() {
            for _ in 0..self.trajectory_frames {
                trajectory.push(root_pos);
            }
            return trajectory;
        }

        let prev = &history[0];
        let prev_root = prev.joints[0].position;
        let velocity = root_pos - prev_root;

        for i in 1..=self.trajectory_frames {
            let predicted = root_pos + velocity * (i as f32);
            trajectory.push(predicted);
        }
        trajectory
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_joint(x: f32, y: f32, z: f32) -> Joint {
        Joint::new("test".to_string(), Vec3::new(x, y, z), [0.0, 0.0, 0.0, 1.0])
    }

    fn create_test_pose(frame: u32, positions: Vec<(f32, f32, f32)>) -> Pose {
        let joints = positions
            .into_iter()
            .enumerate()
            .map(|(i, (x, y, z))| {
                Joint::new(
                    format!("joint_{}", i),
                    Vec3::new(x, y, z),
                    [0.0, 0.0, 0.0, 1.0],
                )
            })
            .collect();
        Pose::new(frame, joints)
    }

    #[test]
    fn test_joint_creation() {
        let joint = create_test_joint(1.0, 2.0, 3.0);
        assert_eq!(joint.position.x, 1.0);
        assert_eq!(joint.position.y, 2.0);
        assert_eq!(joint.position.z, 3.0);
    }

    #[test]
    fn test_joint_normalization() {
        let mut joint = Joint::new("test".to_string(), Vec3::ZERO, [1.0, 1.0, 1.0, 1.0]);
        joint.normalize_rotation();
        let [x, y, z, w] = joint.rotation;
        let len = (x * x + y * y + z * z + w * w).sqrt();
        assert!((len - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_pose_creation() {
        let pose = create_test_pose(0, vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)]);
        assert_eq!(pose.frame, 0);
        assert_eq!(pose.num_joints(), 2);
    }

    #[test]
    fn test_pose_get_joint() {
        let pose = create_test_pose(0, vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)]);
        let joint = pose.get_joint(0).unwrap();
        assert_eq!(joint.position.x, 0.0);
    }

    #[test]
    fn test_pose_features_creation() {
        let features = PoseFeatures::new(
            0,
            vec![0.0, 0.0, 0.0],
            vec![0.1, 0.1, 0.1],
            vec![0.01, 0.01, 0.01],
            vec![Vec3::new(1.0, 0.0, 0.0)],
        );
        assert_eq!(features.frame, 0);
        assert!(!features.feature_vector.is_empty());
    }

    #[test]
    fn test_feature_vector_magnitude() {
        let features = PoseFeatures::new(
            0,
            vec![3.0, 4.0],
            vec![],
            vec![],
            vec![],
        );
        let mag = features.magnitude();
        assert!((mag - 5.0).abs() < 1e-5);
    }

    #[test]
    fn test_feature_vector_normalization() {
        let features = PoseFeatures::new(
            0,
            vec![3.0, 4.0],
            vec![],
            vec![],
            vec![],
        );
        let normalized = features.normalized();
        let mag = (normalized.iter().map(|x| x * x).sum::<f32>()).sqrt();
        assert!((mag - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_feature_extractor_creation() {
        let extractor = FeatureExtractor::new(10, 5);
        assert_eq!(extractor.max_history, 10);
        assert_eq!(extractor.trajectory_frames, 5);
    }

    #[test]
    fn test_extract_positions() {
        let pose = create_test_pose(0, vec![(1.0, 2.0, 3.0), (4.0, 5.0, 6.0)]);
        let extractor = FeatureExtractor::new(10, 5);
        let positions = extractor.extract_positions(&pose);
        assert_eq!(positions, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn test_extract_velocities_no_history() {
        let pose = create_test_pose(0, vec![(0.0, 0.0, 0.0)]);
        let history = VecDeque::new();
        let extractor = FeatureExtractor::new(10, 5);
        let velocities = extractor.extract_velocities(&pose, &history);
        assert_eq!(velocities, vec![0.0, 0.0, 0.0]);
    }

    #[test]
    fn test_extract_velocities_with_history() {
        let pose1 = create_test_pose(0, vec![(0.0, 0.0, 0.0)]);
        let pose2 = create_test_pose(1, vec![(1.0, 0.0, 0.0)]);
        let mut history = VecDeque::new();
        history.push_back(pose1);
        let extractor = FeatureExtractor::new(10, 5);
        let velocities = extractor.extract_velocities(&pose2, &history);
        assert_eq!(velocities[0], 1.0); // x velocity
        assert_eq!(velocities[1], 0.0); // y velocity
        assert_eq!(velocities[2], 0.0); // z velocity
    }

    #[test]
    fn test_extract_accelerations_insufficient_history() {
        let pose = create_test_pose(0, vec![(0.0, 0.0, 0.0)]);
        let history = VecDeque::new();
        let extractor = FeatureExtractor::new(10, 5);
        let accelerations = extractor.extract_accelerations(&pose, &history);
        assert_eq!(accelerations, vec![0.0, 0.0, 0.0]);
    }

    #[test]
    fn test_predict_trajectory_no_history() {
        let pose = create_test_pose(0, vec![(0.0, 0.0, 0.0)]);
        let history = VecDeque::new();
        let extractor = FeatureExtractor::new(10, 5);
        let trajectory = extractor.predict_trajectory(&pose, &history);
        assert_eq!(trajectory.len(), 5);
        assert!(trajectory.iter().all(|p| p.distance(Vec3::ZERO) < 1e-5));
    }

    #[test]
    fn test_predict_trajectory_with_history() {
        let pose1 = create_test_pose(0, vec![(0.0, 0.0, 0.0)]);
        let pose2 = create_test_pose(1, vec![(1.0, 0.0, 0.0)]);
        let mut history = VecDeque::new();
        history.push_back(pose1);
        let extractor = FeatureExtractor::new(10, 5);
        let trajectory = extractor.predict_trajectory(&pose2, &history);
        assert_eq!(trajectory.len(), 5);
        // First predicted position should be (2.0, 0.0, 0.0)
        assert!((trajectory[0].x - 2.0).abs() < 1e-5);
    }

    #[test]
    fn test_extract_full_features() {
        let pose1 = create_test_pose(0, vec![(0.0, 0.0, 0.0)]);
        let pose2 = create_test_pose(1, vec![(1.0, 0.0, 0.0)]);
        let mut history = VecDeque::new();
        history.push_back(pose1);
        let extractor = FeatureExtractor::new(10, 5);
        let features = extractor.extract(&pose2, &history);
        assert_eq!(features.frame, 1);
        assert!(!features.positions.is_empty());
        assert!(!features.velocities.is_empty());
        assert!(!features.trajectory.is_empty());
    }

    #[test]
    fn test_feature_extraction_deterministic() {
        let pose1 = create_test_pose(0, vec![(0.0, 0.0, 0.0)]);
        let pose2 = create_test_pose(1, vec![(1.0, 2.0, 3.0)]);
        let mut history = VecDeque::new();
        history.push_back(pose1);
        let extractor = FeatureExtractor::new(10, 5);

        let features1 = extractor.extract(&pose2, &history);
        let features2 = extractor.extract(&pose2, &history);

        assert_eq!(features1.positions, features2.positions);
        assert_eq!(features1.velocities, features2.velocities);
    }

    #[test]
    fn test_multiple_joints_extraction() {
        let pose = create_test_pose(
            0,
            vec![
                (0.0, 0.0, 0.0),
                (1.0, 1.0, 1.0),
                (2.0, 2.0, 2.0),
                (3.0, 3.0, 3.0),
            ],
        );
        let extractor = FeatureExtractor::new(10, 5);
        let positions = extractor.extract_positions(&pose);
        assert_eq!(positions.len(), 12); // 4 joints * 3 dimensions
    }
}
