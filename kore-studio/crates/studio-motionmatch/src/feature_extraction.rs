//! Motion feature extraction
use glam::Vec3;
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    pub name: String,
    pub position: Vec3,
    pub rotation: [f32; 4],
}

impl Joint {
    pub fn new(name: String, position: Vec3, rotation: [f32; 4]) -> Self {
        Joint { name, position, rotation }
    }
    
    pub fn normalize_rotation(&mut self) {
        let [x, y, z, w] = self.rotation;
        let len = (x*x + y*y + z*z + w*w).sqrt();
        if len > 1e-6 {
            let inv = 1.0/len;
            self.rotation = [x*inv, y*inv, z*inv, w*inv];
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pose {
    pub frame: u32,
    pub joints: Vec<Joint>,
}

impl Pose {
    pub fn new(frame: u32, joints: Vec<Joint>) -> Self {
        Pose { frame, joints }
    }
    
    pub fn num_joints(&self) -> usize { self.joints.len() }
    pub fn get_joint(&self, idx: usize) -> Option<&Joint> { self.joints.get(idx) }
}

#[derive(Clone, Debug)]
pub struct PoseFeatures {
    pub frame: u32,
    pub positions: Vec<f32>,
    pub velocities: Vec<f32>,
    pub accelerations: Vec<f32>,
    pub trajectory: Vec<Vec3>,
    pub feature_vector: Vec<f32>,
}

impl PoseFeatures {
    pub fn new(frame: u32, positions: Vec<f32>, velocities: Vec<f32>, accelerations: Vec<f32>, trajectory: Vec<Vec3>) -> Self {
        let mut fv = positions.clone();
        fv.extend_from_slice(&velocities);
        fv.extend_from_slice(&accelerations);
        for p in &trajectory { fv.extend_from_slice(&[p.x, p.y, p.z]); }
        PoseFeatures { frame, positions, velocities, accelerations, trajectory, feature_vector: fv }
    }
    
    pub fn magnitude(&self) -> f32 { self.feature_vector.iter().map(|x| x*x).sum::<f32>().sqrt() }
    pub fn normalized(&self) -> Vec<f32> {
        let m = self.magnitude();
        if m > 1e-6 { self.feature_vector.iter().map(|x| x/m).collect() }
        else { self.feature_vector.clone() }
    }
}

pub struct FeatureExtractor {
    pub max_history: usize,
    pub trajectory_frames: usize,
}

impl FeatureExtractor {
    pub fn new(max_history: usize, trajectory_frames: usize) -> Self {
        FeatureExtractor { max_history, trajectory_frames }
    }
    
    pub fn extract(&self, current: &Pose, history: &VecDeque<Pose>) -> PoseFeatures {
        let positions = self.extract_positions(current);
        let velocities = self.extract_velocities(current, history);
        let accelerations = self.extract_accelerations(current, history);
        let trajectory = self.predict_trajectory(current, history);
        PoseFeatures::new(current.frame, positions, velocities, accelerations, trajectory)
    }
    
    fn extract_positions(&self, pose: &Pose) -> Vec<f32> {
        let mut p = Vec::new();
        for j in &pose.joints { p.extend_from_slice(&[j.position.x, j.position.y, j.position.z]); }
        p
    }
    
    fn extract_velocities(&self, current: &Pose, history: &VecDeque<Pose>) -> Vec<f32> {
        let mut v = Vec::new();
        if history.is_empty() {
            for _ in &current.joints { v.extend_from_slice(&[0.0, 0.0, 0.0]); }
            return v;
        }
        let prev = &history[0];
        let dt = (current.frame as f32 - prev.frame as f32).max(1.0);
        for (c, p) in current.joints.iter().zip(prev.joints.iter()) {
            let vel = (c.position - p.position) / dt;
            v.extend_from_slice(&[vel.x, vel.y, vel.z]);
        }
        v
    }
    
    fn extract_accelerations(&self, current: &Pose, history: &VecDeque<Pose>) -> Vec<f32> {
        let mut a = Vec::new();
        if history.len() < 2 {
            for _ in &current.joints { a.extend_from_slice(&[0.0, 0.0, 0.0]); }
            return a;
        }
        let p1 = &history[0];
        let p2 = &history[1];
        let dt1 = (current.frame as f32 - p1.frame as f32).max(1.0);
        let dt2 = (p1.frame as f32 - p2.frame as f32).max(1.0);
        for (c, pj) in current.joints.iter().zip(p1.joints.iter()) {
            let v1 = (c.position - pj.position) / dt1;
            let v2 = (pj.position - p2.joints[0].position) / dt2;
            let acc = (v1 - v2) / ((dt1+dt2)/2.0);
            a.extend_from_slice(&[acc.x, acc.y, acc.z]);
        }
        a
    }
    
    fn predict_trajectory(&self, pose: &Pose, history: &VecDeque<Pose>) -> Vec<Vec3> {
        let mut t = Vec::new();
        if pose.joints.is_empty() { return t; }
        let root = pose.joints[0].position;
        if history.is_empty() {
            for _ in 0..self.trajectory_frames { t.push(root); }
            return t;
        }
        let prev_root = history[0].joints[0].position;
        let vel = root - prev_root;
        for i in 1..=self.trajectory_frames { t.push(root + vel * (i as f32)); }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_joint() { let j = Joint::new(r.into(), Vec3::ZERO, [0.,0.,0.,1.]); assert_eq!(j.position, Vec3::ZERO); }
    #[test]
    fn test_pose() { let p = Pose::new(0, vec![]); assert_eq!(p.num_joints(), 0); }
    #[test]
    fn test_features() { let f = PoseFeatures::new(0, vec![1.,2.,3.], vec![], vec![], vec![]); assert_eq!(f.frame, 0); }
    #[test]
    fn test_extractor() { let e = FeatureExtractor::new(10, 5); assert_eq!(e.max_history, 10); }
    #[test]
    fn test_positions() { let j = Joint::new(r.into(), Vec3::new(1., 2., 3.), [0.,0.,0.,1.]); let p = Pose::new(0, vec![j]); let e = FeatureExtractor::new(10,5); let pos = e.extract_positions(&p); assert_eq!(pos[0], 1.0); }
    #[test]
    fn test_normalize() { let mut j = Joint::new(r.into(), Vec3::ZERO, [1.,1.,1.,1.]); j.normalize_rotation(); let len = (j.rotation.iter().map(|x| x*x).sum::<f32>()).sqrt(); assert!((len-1.0).abs() < 1e-5); }
    #[test]
    fn test_magnitude() { let f = PoseFeatures::new(0, vec![3., 4.], vec![], vec![], vec![]); assert!((f.magnitude()-5.0).abs() < 1e-5); }
    #[test]
    fn test_normalize_features() { let f = PoseFeatures::new(0, vec![3.,4.], vec![], vec![], vec![]); let n = f.normalized(); let len = (n.iter().map(|x| x*x).sum::<f32>()).sqrt(); assert!((len-1.0).abs() < 1e-5); }
    #[test]
    fn test_vel_empty_hist() { let p = Pose::new(0, vec![Joint::new(r.into(), Vec3::ZERO, [0.,0.,0.,1.])]); let e = FeatureExtractor::new(10,5); let v = e.extract_velocities(&p, &VecDeque::new()); assert_eq!(v, vec![0.,0.,0.]); }
    #[test]
    fn test_trajectory() { let p = Pose::new(0, vec![Joint::new(r.into(), Vec3::ZERO, [0.,0.,0.,1.])]); let e = FeatureExtractor::new(10,5); let t = e.predict_trajectory(&p, &VecDeque::new()); assert_eq!(t.len(), 5); }
    #[test]
    fn test_deterministic() { let p1 = Pose::new(0, vec![Joint::new(r.into(), Vec3::ZERO, [0.,0.,0.,1.])]); let p2 = Pose::new(1, vec![Joint::new(r.into(), Vec3::new(1.,0.,0.), [0.,0.,0.,1.])]); let mut h = VecDeque::new(); h.push_back(p1); let e = FeatureExtractor::new(10,5); let f1 = e.extract(&p2, &h); let f2 = e.extract(&p2, &h); assert_eq!(f1.positions, f2.positions); }
    #[test]
    fn test_multi_joint() { let joints = vec![Joint::new(r.into(), Vec3::ZERO, [0.,0.,0.,1.]), Joint::new(h.into(), Vec3::new(1.,0.,0.), [0.,0.,0.,1.])]; let p = Pose::new(0, joints); let e = FeatureExtractor::new(10,5); let pos = e.extract_positions(&p); assert_eq!(pos.len(), 6); }
    #[test]
    fn test_vel_with_hist() { let p1 = Pose::new(0, vec![Joint::new(r.into(), Vec3::ZERO, [0.,0.,0.,1.])]); let p2 = Pose::new(1, vec![Joint::new(r.into(), Vec3::new(1.,0.,0.), [0.,0.,0.,1.])]); let mut h = VecDeque::new(); h.push_back(p1); let e = FeatureExtractor::new(10,5); let v = e.extract_velocities(&p2, &h); assert_eq!(v[0], 1.0); }
    #[test]
    fn test_accel_insuff() { let p = Pose::new(0, vec![Joint::new(r.into(), Vec3::ZERO, [0.,0.,0.,1.])]); let e = FeatureExtractor::new(10,5); let a = e.extract_accelerations(&p, &VecDeque::new()); assert_eq!(a, vec![0.,0.,0.]); }
    #[test]
    fn test_full_extract() { let p1 = Pose::new(0, vec![Joint::new(r.into(), Vec3::ZERO, [0.,0.,0.,1.])]); let p2 = Pose::new(1, vec![Joint::new(r.into(), Vec3::new(1.,0.,0.), [0.,0.,0.,1.])]); let mut h = VecDeque::new(); h.push_back(p1); let e = FeatureExtractor::new(10,5); let f = e.extract(&p2, &h); assert_eq!(f.frame, 1); assert!(!f.positions.is_empty()); }
}
