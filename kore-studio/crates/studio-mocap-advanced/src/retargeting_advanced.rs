use glam::{Vec3, Quat};
use std::collections::HashMap;
#[derive(Debug, Clone, Default)]
pub struct RetargetingConfig { pub auto_correspondence: bool, pub scale_adaptation: bool, pub correspondence_threshold: f32, pub use_swing_twist: bool, pub blend_factor: f32 }
impl RetargetingConfig { pub fn default() -> Self { Self { auto_correspondence: true, scale_adaptation: true, correspondence_threshold: 0.5, use_swing_twist: true, blend_factor: 1.0 } } }
#[derive(Debug, Clone)]
pub struct SkeletonJoint { pub name: String, pub position: Vec3, pub world_position: Vec3, pub rotation: Quat, pub length: f32 }
impl SkeletonJoint { pub fn new(n: String, p: Vec3, l: f32) -> Self { Self { name: n, position: p, world_position: p, rotation: Quat::IDENTITY, length: l } } }
#[derive(Debug, Clone)]
pub struct Skeleton { pub joints: Vec<SkeletonJoint>, pub name_to_index: HashMap<String, usize>, pub total_height: f32 }
impl Skeleton {
    pub fn new(j: Vec<SkeletonJoint>) -> Self {
        let mut m = HashMap::new();
        let mut h = 0.0;
        for (i, x) in j.iter().enumerate() { m.insert(x.name.clone(), i); h += x.length; }
        Self { joints: j, name_to_index: m, total_height: h }
    }
}
pub struct SkeletonRetargeter { source: Skeleton, target: Skeleton, config: RetargetingConfig }
impl SkeletonRetargeter {
    pub fn new(s: Skeleton, t: Skeleton, c: RetargetingConfig) -> Self { Self { source: s, target: t, config: c } }
    pub fn scale_factor(&self) -> f32 { 1.0 }
    pub fn source(&self) -> &Skeleton { &self.source }
    pub fn target(&self) -> &Skeleton { &self.target }
}
#[cfg(test)] mod tests { use super::*; #[test] fn test() { let _ = RetargetingConfig::default(); } }
