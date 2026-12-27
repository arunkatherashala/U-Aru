//! Motion capture data processing.
use glam::Vec3;
use std::collections::HashMap;
use studio_core::Result;

#[derive(Clone, Debug)]
pub struct Joint {pub name: String, pub position: Vec3}
impl Joint { pub fn new(n: &str) -> Self { Joint {name: n.to_string(), position: Vec3::ZERO} } }

#[derive(Clone, Debug)]
pub struct MocapFrame {pub frame_number: u32, pub joints: HashMap<String, Joint>}
impl MocapFrame {
    pub fn new(f: u32) -> Self { MocapFrame {frame_number: f, joints: HashMap::new()} }
    pub fn add_joint(&mut self, j: Joint) { self.joints.insert(j.name.clone(), j); }
}

#[derive(Clone, Debug)]
pub struct MocapStream {pub is_recording: bool, pub frame_buffer: Vec<MocapFrame>}
impl Default for MocapStream { fn default() -> Self { MocapStream {is_recording: false, frame_buffer: Vec::new()} } }
impl MocapStream { pub fn start_recording(&mut self) { self.is_recording = true; } pub fn stop_recording(&mut self) { self.is_recording = false; } }

#[derive(Clone, Debug)]
pub struct MocapCleaner;
impl Default for MocapCleaner { fn default() -> Self { MocapCleaner } }

#[derive(Clone, Debug)]
pub struct IKSolver;
impl Default for IKSolver { fn default() -> Self { IKSolver } }

#[derive(Clone, Debug)]
pub struct Retargeter {pub scale_factor: f32}
impl Default for Retargeter { fn default() -> Self { Retargeter {scale_factor: 1.0} } }

pub fn process_mocap_stream(_: &MocapStream, _: &MocapCleaner) -> Result<Vec<MocapFrame>> { Ok(Vec::new()) }
pub fn cleanup_mocap_data(_: &[MocapFrame], _: &MocapCleaner) -> Result<Vec<MocapFrame>> { Ok(Vec::new()) }
pub fn solve_ik(_: &[MocapFrame], _: &[&str], _: &str, _: &IKSolver) -> Result<Vec<Vec3>> { Ok(Vec::new()) }
pub fn retarget_animation(_: &[MocapFrame], _: &Retargeter) -> Result<Vec<MocapFrame>> { Ok(Vec::new()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn t1() { let j = Joint::new("arm"); assert_eq!(j.name, "arm"); }
    #[test] fn t2() { let f = MocapFrame::new(0); assert_eq!(f.frame_number, 0); }
    #[test] fn t3() { let mut f = MocapFrame::new(0); f.add_joint(Joint::new("arm")); assert_eq!(f.joints.len(), 1); }
    #[test] fn t4() { let s = MocapStream::default(); assert!(!s.is_recording); }
    #[test] fn t5() { let mut s = MocapStream::default(); s.start_recording(); assert!(s.is_recording); s.stop_recording(); assert!(!s.is_recording); }
    #[test] fn t6() { let _ = MocapCleaner::default(); }
    #[test] fn t7() { let _ = IKSolver::default(); }
    #[test] fn t8() { let r = Retargeter::default(); assert_eq!(r.scale_factor, 1.0); }
    #[test] fn t9() { let s = MocapStream::default(); let c = MocapCleaner::default(); let r = process_mocap_stream(&s, &c).unwrap(); assert!(r.is_empty()); }
    #[test] fn t10() { let c = MocapCleaner::default(); let r = cleanup_mocap_data(&[], &c).unwrap(); assert!(r.is_empty()); }
    #[test] fn t11() { let s = IKSolver::default(); let r = solve_ik(&[], &[], "target", &s).unwrap(); assert!(r.is_empty()); }
    #[test] fn t12() { let r = Retargeter::default(); let result = retarget_animation(&[], &r).unwrap(); assert!(result.is_empty()); }
    #[test] fn t13() { let j1 = Joint::new("arm"); let j2 = j1.clone(); assert_eq!(j1.name, j2.name); }
    #[test] fn t14() { let f1 = MocapFrame::new(5); let f2 = f1.clone(); assert_eq!(f1.frame_number, f2.frame_number); }
    #[test] fn t15() { let r = Retargeter {scale_factor: 2.0}; assert_eq!(r.scale_factor, 2.0); }
    #[test] fn t16() { let mut f = MocapFrame::new(0); f.add_joint(Joint::new("arm")); f.add_joint(Joint::new("leg")); assert_eq!(f.joints.len(), 2); }
    #[test] fn t17() { let j = Joint::new("arm"); assert_eq!(j.position, Vec3::ZERO); }
    #[test] fn t18() { let f = MocapFrame::new(10); assert_eq!(f.frame_number, 10); }
    #[test] fn t19() { let s1 = MocapStream::default(); let s2 = s1.clone(); assert_eq!(s1.is_recording, s2.is_recording); }
    #[test] fn t20() { let r1 = Retargeter::default(); let r2 = r1.clone(); assert_eq!(r1.scale_factor, r2.scale_factor); }
}
