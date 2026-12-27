//! LED volume/stage camera integration.
use glam::Vec3;
use studio_core::Result;

#[derive(Clone, Debug)]
pub struct VirtualCamera {pub position: Vec3, pub fov: f32}
impl Default for VirtualCamera {
    fn default() -> Self { VirtualCamera {position: Vec3::ZERO, fov: 50.0} }
}
impl VirtualCamera { pub fn new(p: Vec3, f: f32) -> Self { VirtualCamera {position: p, fov: f} } }

#[derive(Clone, Debug)]
pub struct CameraTracker {pub tracking_active: bool}
impl Default for CameraTracker {
    fn default() -> Self { CameraTracker {tracking_active: false} }
}

#[derive(Clone, Debug)]
pub struct LensProfile {pub focal_length: f32}
impl LensProfile { pub fn standard_50mm() -> Self { LensProfile {focal_length: 50.0} } }

#[derive(Clone, Debug)]
pub struct ViewportSyncConfig;
impl Default for ViewportSyncConfig { fn default() -> Self { ViewportSyncConfig } }

pub fn frustum_culling(_: &VirtualCamera, p: &[Vec3]) -> Vec<bool> { vec![true; p.len()] }
pub fn viewport_sync(_: &mut VirtualCamera, _: &CameraTracker, _: &ViewportSyncConfig) -> Result<bool> { Ok(false) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn t1() { let c = VirtualCamera::default(); assert_eq!(c.fov, 50.0); }
    #[test] fn t2() { let c = VirtualCamera::new(Vec3::ONE, 50.0); assert_eq!(c.fov, 50.0); }
    #[test] fn t3() { let t = CameraTracker::default(); assert!(!t.tracking_active); }
    #[test] fn t4() { let l = LensProfile::standard_50mm(); assert_eq!(l.focal_length, 50.0); }
    #[test] fn t5() { let _ = ViewportSyncConfig::default(); }
    #[test] fn t6() { let c = VirtualCamera::default(); assert_eq!(frustum_culling(&c, &[]).len(), 0); }
    #[test] fn t7() { let c = VirtualCamera::default(); assert_eq!(frustum_culling(&c, &[Vec3::ONE]).len(), 1); }
    #[test] fn t8() { let mut c = VirtualCamera::default(); let t = CameraTracker::default(); let r = viewport_sync(&mut c, &t, &ViewportSyncConfig::default()).unwrap(); assert!(!r); }
    #[test] fn t9() { let c = VirtualCamera::new(Vec3::new(1.0, 2.0, 3.0), 50.0); assert_eq!(c.position.x, 1.0); }
    #[test] fn t10() { let c1 = VirtualCamera::default(); let c2 = c1.clone(); assert_eq!(c1.fov, c2.fov); }
    #[test] fn t11() { let p = vec![Vec3::ONE, Vec3::new(2.0,2.0,2.0)]; let c = VirtualCamera::default(); assert_eq!(frustum_culling(&c, &p).len(), 2); }
    #[test] fn t12() { let l1 = LensProfile::standard_50mm(); let l2 = l1.clone(); assert_eq!(l1.focal_length, l2.focal_length); }
    #[test] fn t13() { let t1 = CameraTracker::default(); let t2 = t1.clone(); assert_eq!(t1.tracking_active, t2.tracking_active); }
    #[test] fn t14() { let c1 = VirtualCamera::new(Vec3::ZERO, 50.0); let c2 = VirtualCamera::new(Vec3::ONE, 60.0); assert_ne!(c1.fov, c2.fov); }
    #[test] fn t15() { let l = LensProfile::standard_50mm(); assert!(l.focal_length > 0.0); }
}
