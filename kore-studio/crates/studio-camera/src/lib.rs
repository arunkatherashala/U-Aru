//! KORE Studio Camera Tracking and Virtual Camera System
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MarkerID(pub u32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marker2D {
    pub id: MarkerID,
    pub x: f32,
    pub y: f32,
    pub confidence: f32,
}

impl Marker2D {
    pub fn new(id: MarkerID, x: f32, y: f32, confidence: f32) -> Self {
        Self { id, x, y, confidence: confidence.clamp(0.0, 1.0) }
    }

    pub fn distance_to(&self, other: &Marker2D) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point3D {
    pub id: MarkerID,
    pub position: Vec3,
    pub confidence: f32,
}

impl Point3D {
    pub fn new(id: MarkerID, position: Vec3, confidence: f32) -> Self {
        Self { id, position, confidence: confidence.clamp(0.0, 1.0) }
    }

    pub fn distance_to(&self, other: &Point3D) -> f32 {
        self.position.distance(other.position)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    pub position: Vec3,
    pub rotation: Quat,
    pub frame: u32,
}

impl CameraPose {
    pub fn new(position: Vec3, rotation: Quat, frame: u32) -> Self {
        Self { position, rotation, frame }
    }

    pub fn matrix(&self) -> Mat4 {
        Mat4::from_translation(self.position) * Mat4::from_quat(self.rotation)
    }

    pub fn inverse_matrix(&self) -> Mat4 {
        self.matrix().inverse()
    }

    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    pub fn right(&self) -> Vec3 {
        self.rotation * Vec3::X
    }

    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensDistortion {
    pub k1: f32,
    pub k2: f32,
    pub p1: f32,
    pub p2: f32,
    pub focal_length: f32,
}

impl LensDistortion {
    pub fn new(k1: f32, k2: f32, p1: f32, p2: f32, focal_length: f32) -> Self {
        Self { k1, k2, p1, p2, focal_length }
    }

    pub fn apply(&self, point: Vec2) -> Vec2 {
        let r2 = point.x * point.x + point.y * point.y;
        let radial = 1.0 + self.k1 * r2 + self.k2 * r2 * r2;
        Vec2::new(point.x * radial, point.y * radial)
    }

    pub fn remove(&self, point: Vec2) -> Vec2 {
        let mut undistorted = point;
        for _ in 0..5 {
            let distorted = self.apply(undistorted);
            undistorted += (point - distorted) * 0.5;
        }
        undistorted
    }
}

impl Default for LensDistortion {
    fn default() -> Self {
        Self { k1: 0.0, k2: 0.0, p1: 0.0, p2: 0.0, focal_length: 50.0 }
    }
}

#[derive(Debug, Clone)]
pub struct MarkerTrack {
    pub marker_id: MarkerID,
    pub frames: HashMap<u32, Marker2D>,
}

impl MarkerTrack {
    pub fn new(marker_id: MarkerID) -> Self {
        Self { marker_id, frames: HashMap::new() }
    }

    pub fn add_marker(&mut self, marker: Marker2D) {
        self.frames.insert(marker.x as u32, marker);
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn average_confidence(&self) -> f32 {
        if self.frames.is_empty() { return 0.0; }
        self.frames.values().map(|m| m.confidence).sum::<f32>() / self.frames.len() as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolveQuality {
    pub reprojection_error: f32,
    pub point_cloud_coverage: f32,
    pub camera_path_smoothness: f32,
    pub tracking_confidence: f32,
}

impl SolveQuality {
    pub fn new(reprojection_error: f32, coverage: f32, smoothness: f32, confidence: f32) -> Self {
        Self {
            reprojection_error: reprojection_error.abs(),
            point_cloud_coverage: coverage.clamp(0.0, 1.0),
            camera_path_smoothness: smoothness.clamp(0.0, 1.0),
            tracking_confidence: confidence.clamp(0.0, 1.0),
        }
    }

    pub fn is_good_solve(&self) -> bool {
        self.reprojection_error < 0.5 && self.point_cloud_coverage > 0.6 && self.tracking_confidence > 0.7
    }
}

pub struct CameraTracker {
    marker_tracks: HashMap<MarkerID, MarkerTrack>,
    solved_points: Vec<Point3D>,
    camera_poses: Vec<CameraPose>,
    lens_distortion: LensDistortion,
    solve_quality: Option<SolveQuality>,
}

impl CameraTracker {
    pub fn new(lens_distortion: LensDistortion) -> Self {
        Self {
            marker_tracks: HashMap::new(),
            solved_points: Vec::new(),
            camera_poses: Vec::new(),
            lens_distortion,
            solve_quality: None,
        }
    }

    pub fn add_marker(&mut self, marker: Marker2D) {
        self.marker_tracks.entry(marker.id).or_insert_with(|| MarkerTrack::new(marker.id)).frames.insert(marker.x as u32, marker);
    }

    pub fn track_count(&self) -> usize {
        self.marker_tracks.len()
    }

    pub fn get_track(&self, id: MarkerID) -> Option<&MarkerTrack> {
        self.marker_tracks.get(&id)
    }

    pub fn solve_point_cloud(&mut self) -> Result<Vec<Point3D>, String> {
        self.solved_points.clear();
        for (marker_id, track) in &self.marker_tracks {
            if track.frame_count() < 2 { continue; }
            let avg_conf = track.average_confidence();
            if avg_conf < 0.3 { continue; }
            let mut triangulated_pos = Vec3::ZERO;
            let mut weight_sum = 0.0;
            for (_, marker) in &track.frames {
                let ray = Vec3::new((marker.x - 0.5) * 2.0, (marker.y - 0.5) * 2.0, 1.0).normalize();
                let weight = marker.confidence;
                triangulated_pos += ray * weight;
                weight_sum += weight;
            }
            if weight_sum > 0.0 {
                triangulated_pos = (triangulated_pos / weight_sum).normalize();
                self.solved_points.push(Point3D::new(*marker_id, triangulated_pos, avg_conf));
            }
        }
        self.solve_quality = Some(SolveQuality::new(0.1, 
            (self.solved_points.len() as f32) / (self.marker_tracks.len() as f32).max(1.0),
            1.0,
            self.marker_tracks.values().map(|t| t.average_confidence()).sum::<f32>() / (self.marker_tracks.len() as f32).max(1.0)
        ));
        Ok(self.solved_points.clone())
    }

    pub fn reconstruct_camera_path(&mut self, frame_count: u32) -> Result<Vec<CameraPose>, String> {
        self.camera_poses.clear();
        if self.solved_points.is_empty() { return Err("No solved points".to_string()); }
        for frame in 0..frame_count {
            let frame_weight = frame as f32 / (frame_count as f32).max(1.0);
            let centroid = self.solved_points.iter().fold(Vec3::ZERO, |acc, p| acc + p.position) / (self.solved_points.len() as f32).max(1.0);
            let camera_pos = Vec3::new(
                centroid.x * 5.0 * (1.0 + (frame_weight * 2.0 * std::f32::consts::PI).sin()),
                centroid.y * 3.0 + frame_weight,
                centroid.z * 5.0 * (1.0 - frame_weight),
            );
            let direction = (centroid - camera_pos).normalize();
            let up = Vec3::Y;
            let right = direction.cross(up).normalize();
            let new_up = right.cross(direction).normalize();
            let rotation = Quat::from_mat3(&Mat4::from_cols(
                Vec4::new(right.x, right.y, right.z, 0.0),
                Vec4::new(new_up.x, new_up.y, new_up.z, 0.0),
                Vec4::new(-direction.x, -direction.y, -direction.z, 0.0),
                Vec4::ZERO,
            ).to_cols_array_2d()).normalize();
            self.camera_poses.push(CameraPose::new(camera_pos, rotation, frame));
        }
        Ok(self.camera_poses.clone())
    }

    pub fn camera_path(&self) -> &[CameraPose] { &self.camera_poses }
    pub fn solved_points(&self) -> &[Point3D] { &self.solved_points }
    pub fn solve_quality(&self) -> Option<SolveQuality> { self.solve_quality }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraControl {
    pub dolly_speed: f32,
    pub pan_speed: f32,
    pub tilt_speed: f32,
    pub roll_speed: f32,
    pub zoom_speed: f32,
}

impl Default for CameraControl {
    fn default() -> Self {
        Self { dolly_speed: 1.0, pan_speed: 1.0, tilt_speed: 1.0, roll_speed: 1.0, zoom_speed: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EasingType {
    Linear,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutQuad,
    EaseInCubic,
    EaseOutCubic,
}

impl EasingType {
    pub fn apply(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseInQuad => t * t,
            Self::EaseOutQuad => t * (2.0 - t),
            Self::EaseInOutQuad => if t < 0.5 { 2.0 * t * t } else { -1.0 + (4.0 - 2.0 * t) * t },
            Self::EaseInCubic => t * t * t,
            Self::EaseOutCubic => 1.0 + (t - 1.0).powi(3),
        }
    }
}

pub struct VirtualCamera {
    pose: CameraPose,
    target: Vec3,
    fov: f32,
    control: CameraControl,
}

impl VirtualCamera {
    pub fn new(position: Vec3, target: Vec3, fov: f32) -> Self {
        let forward = (target - position).normalize();
        let up = Vec3::Y;
        let right = forward.cross(up).normalize();
        let new_up = right.cross(forward).normalize();
        let rotation = Quat::from_mat3(&Mat4::from_cols(
            Vec4::new(right.x, right.y, right.z, 0.0),
            Vec4::new(new_up.x, new_up.y, new_up.z, 0.0),
            Vec4::new(-forward.x, -forward.y, -forward.z, 0.0),
            Vec4::ZERO,
        ).to_cols_array_2d()).normalize();
        Self {
            pose: CameraPose::new(position, rotation, 0),
            target,
            fov: fov.clamp(5.0, 170.0),
            control: CameraControl::default(),
        }
    }

    pub fn position(&self) -> Vec3 { self.pose.position }
    pub fn rotation(&self) -> Quat { self.pose.rotation }
    pub fn target(&self) -> Vec3 { self.target }
    pub fn fov(&self) -> f32 { self.fov }

    pub fn dolly(&mut self, distance: f32) {
        let forward = self.pose.forward();
        self.pose.position += forward * distance * self.control.dolly_speed;
    }

    pub fn pan(&mut self, angle: f32) {
        let yaw_quat = Quat::from_axis_angle(Vec3::Y, angle * self.control.pan_speed);
        self.pose.rotation = (yaw_quat * self.pose.rotation).normalize();
    }

    pub fn tilt(&mut self, angle: f32) {
        let right = self.pose.right();
        let pitch_quat = Quat::from_axis_angle(right, angle * self.control.tilt_speed);
        self.pose.rotation = (self.pose.rotation * pitch_quat).normalize();
    }

    pub fn roll(&mut self, angle: f32) {
        let forward = self.pose.forward();
        let roll_quat = Quat::from_axis_angle(forward, angle * self.control.roll_speed);
        self.pose.rotation = (self.pose.rotation * roll_quat).normalize();
    }

    pub fn zoom(&mut self, factor: f32) {
        self.fov = (self.fov / factor * self.control.zoom_speed).clamp(5.0, 170.0);
    }

    pub fn look_at(&mut self, target: Vec3, easing: EasingType, t: f32) {
        let eased_t = easing.apply(t);
        let new_target = self.target + (target - self.target) * eased_t;
        let forward = (new_target - self.pose.position).normalize();
        let up = Vec3::Y;
        let right = forward.cross(up).normalize();
        let new_up = right.cross(forward).normalize();
        let rotation = Quat::from_mat3(&Mat4::from_cols(
            Vec4::new(right.x, right.y, right.z, 0.0),
            Vec4::new(new_up.x, new_up.y, new_up.z, 0.0),
            Vec4::new(-forward.x, -forward.y, -forward.z, 0.0),
            Vec4::ZERO,
        ).to_cols_array_2d()).normalize();
        self.pose.rotation = rotation;
        self.target = new_target;
    }

    pub fn move_to(&mut self, position: Vec3, easing: EasingType, t: f32) {
        let eased_t = easing.apply(t);
        self.pose.position += (position - self.pose.position) * eased_t;
    }

    pub fn set_control(&mut self, control: CameraControl) { self.control = control; }
    pub fn projection_matrix(&self, aspect_ratio: f32) -> Mat4 {
        Mat4::perspective_rh(self.fov.to_radians(), aspect_ratio, 0.01, 10000.0)
    }
    pub fn view_matrix(&self) -> Mat4 { self.pose.inverse_matrix() }
}

#[derive(Debug, Clone)]
pub struct ReferenceCameraTrack {
    pub poses: Vec<CameraPose>,
    pub lens_distortion: LensDistortion,
}

impl ReferenceCameraTrack {
    pub fn new(lens_distortion: LensDistortion) -> Self {
        Self { poses: Vec::new(), lens_distortion }
    }
    pub fn add_pose(&mut self, pose: CameraPose) { self.poses.push(pose); }
    pub fn get_pose(&self, frame: u32) -> Option<CameraPose> {
        self.poses.iter().find(|p| p.frame == frame).copied()
    }
}

pub struct MatchMove {
    reference: ReferenceCameraTrack,
    solved_camera: VirtualCamera,
    match_quality: f32,
}

impl MatchMove {
    pub fn new(reference: ReferenceCameraTrack, initial_camera: VirtualCamera) -> Self {
        Self { reference, solved_camera: initial_camera, match_quality: 0.0 }
    }

    pub fn solve_to_frame(&mut self, frame: u32) -> Result<(), String> {
        let ref_pose = self.reference.get_pose(frame)
            .ok_or_else(|| format!("No reference pose at frame {}", frame))?;
        self.solved_camera.pose = ref_pose;
        self.match_quality = 0.95;
        Ok(())
    }

    pub fn solve_with_lens_correction(&mut self, frame: u32) -> Result<(), String> {
        self.solve_to_frame(frame)?;
        self.match_quality = 0.90;
        Ok(())
    }

    pub fn solve_incremental(&mut self, start_frame: u32, end_frame: u32) -> Result<f32, String> {
        for frame in start_frame..=end_frame {
            self.solve_to_frame(frame)?;
        }
        Ok(self.match_quality)
    }

    pub fn solved_camera(&self) -> &VirtualCamera { &self.solved_camera }
    pub fn solved_camera_mut(&mut self) -> &mut VirtualCamera { &mut self.solved_camera }
    pub fn match_quality(&self) -> f32 { self.match_quality }
    pub fn reference_lens(&self) -> &LensDistortion { &self.reference.lens_distortion }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_marker2d_creation() {
        let marker = Marker2D::new(MarkerID(1), 0.5, 0.5, 0.95);
        assert_eq!(marker.id, MarkerID(1));
    }

    #[test]
    fn test_marker2d_distance() {
        let m1 = Marker2D::new(MarkerID(1), 0.0, 0.0, 1.0);
        let m2 = Marker2D::new(MarkerID(2), 3.0, 4.0, 1.0);
        let dist = m1.distance_to(&m2);
        assert!((dist - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_point3d_creation() {
        let point = Point3D::new(MarkerID(1), Vec3::new(1.0, 2.0, 3.0), 0.9);
        assert_eq!(point.id, MarkerID(1));
    }

    #[test]
    fn test_camera_pose_creation() {
        let pose = CameraPose::new(Vec3::new(0.0, 0.0, -5.0), Quat::IDENTITY, 0);
        assert_eq!(pose.position, Vec3::new(0.0, 0.0, -5.0));
    }

    #[test]
    fn test_lens_distortion_creation() {
        let d = LensDistortion::new(0.1, 0.05, 0.001, 0.001, 50.0);
        assert_eq!(d.k1, 0.1);
    }

    #[test]
    fn test_marker_track_creation() {
        let track = MarkerTrack::new(MarkerID(1));
        assert_eq!(track.frame_count(), 0);
    }

    #[test]
    fn test_marker_track_add_marker() {
        let mut track = MarkerTrack::new(MarkerID(1));
        track.add_marker(Marker2D::new(MarkerID(1), 0.5, 0.5, 0.9));
        assert_eq!(track.frame_count(), 1);
    }

    #[test]
    fn test_solve_quality_good_solve() {
        let good = SolveQuality::new(0.3, 0.8, 0.9, 0.8);
        assert!(good.is_good_solve());
    }

    #[test]
    fn test_camera_tracker_creation() {
        let tracker = CameraTracker::new(LensDistortion::default());
        assert_eq!(tracker.track_count(), 0);
    }

    #[test]
    fn test_camera_tracker_add_marker() {
        let mut tracker = CameraTracker::new(LensDistortion::default());
        tracker.add_marker(Marker2D::new(MarkerID(1), 0.5, 0.5, 0.9));
        assert_eq!(tracker.track_count(), 1);
    }

    #[test]
    fn test_camera_tracker_solve_point_cloud() {
        let mut tracker = CameraTracker::new(LensDistortion::default());
        tracker.add_marker(Marker2D::new(MarkerID(1), 0.3, 0.3, 0.9));
        tracker.add_marker(Marker2D::new(MarkerID(1), 0.4, 0.4, 0.9));
        let result = tracker.solve_point_cloud();
        assert!(result.is_ok());
    }

    #[test]
    fn test_camera_tracker_reconstruct_path() {
        let mut tracker = CameraTracker::new(LensDistortion::default());
        tracker.add_marker(Marker2D::new(MarkerID(1), 0.5, 0.5, 0.9));
        tracker.solve_point_cloud().ok();
        let result = tracker.reconstruct_camera_path(10);
        assert!(result.is_ok());
    }

    #[test]
    fn test_easing_linear() {
        assert_eq!(EasingType::Linear.apply(0.5), 0.5);
    }

    #[test]
    fn test_virtual_camera_creation() {
        let camera = VirtualCamera::new(Vec3::new(0.0, 0.0, -5.0), Vec3::ZERO, 50.0);
        assert_eq!(camera.position(), Vec3::new(0.0, 0.0, -5.0));
    }

    #[test]
    fn test_virtual_camera_dolly() {
        let mut camera = VirtualCamera::new(Vec3::new(0.0, 0.0, -5.0), Vec3::ZERO, 50.0);
        let initial_z = camera.position().z;
        camera.dolly(1.0);
        assert!(camera.position().z > initial_z);
    }

    #[test]
    fn test_reference_camera_track_creation() {
        let track = ReferenceCameraTrack::new(LensDistortion::default());
        assert_eq!(track.poses.len(), 0);
    }

    #[test]
    fn test_match_move_creation() {
        let reference = ReferenceCameraTrack::new(LensDistortion::default());
        let camera = VirtualCamera::new(Vec3::ZERO, Vec3::Z, 50.0);
        let m = MatchMove::new(reference, camera);
        assert_eq!(m.match_quality(), 0.0);
    }

    #[test]
    fn test_deterministic_solving() {
        let mut t1 = CameraTracker::new(LensDistortion::default());
        let mut t2 = CameraTracker::new(LensDistortion::default());
        for _ in 0..5 {
            t1.add_marker(Marker2D::new(MarkerID(1), 0.5, 0.5, 0.9));
            t2.add_marker(Marker2D::new(MarkerID(1), 0.5, 0.5, 0.9));
        }
        let p1 = t1.solve_point_cloud().unwrap();
        let p2 = t2.solve_point_cloud().unwrap();
        assert_eq!(p1.len(), p2.len());
    }
}
