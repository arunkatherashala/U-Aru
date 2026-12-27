use glam::Vec3;
#[derive(Debug, Clone)]
pub struct MotionFeatures { pub positions: Vec<Vec3>, pub velocities: Vec<Vec3>, pub frame_idx: usize, pub is_cycle_start: bool }
impl MotionFeatures {
    pub fn new(p: Vec<Vec3>, v: Vec<Vec3>, f: usize) -> Self { Self { positions: p, velocities: v, frame_idx: f, is_cycle_start: false } }
}
pub struct FeatureExtractor { database: Vec<MotionFeatures> }
impl FeatureExtractor {
    pub fn new() -> Self { Self { database: vec![] } }
    pub fn add_features(&mut self, f: MotionFeatures) { self.database.push(f); }
    pub fn database_size(&self) -> usize { self.database.len() }
}
impl Default for FeatureExtractor { fn default() -> Self { Self::new() } }
pub struct MotionMatcher { extractor: FeatureExtractor }
impl MotionMatcher {
    pub fn new(_: usize, _: usize) -> Self { Self { extractor: FeatureExtractor::new() } }
    pub fn add_motion(&mut self, f: MotionFeatures) { self.extractor.add_features(f); }
    pub fn database_size(&self) -> usize { self.extractor.database_size() }
}
#[cfg(test)] mod tests { use super::*; #[test] fn test() { let m = MotionFeatures::new(vec![], vec![], 0); let mut e = FeatureExtractor::new(); e.add_features(m); } }
