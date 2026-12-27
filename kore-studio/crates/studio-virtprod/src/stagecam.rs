//! LED Volume/Stage Camera Integration
//!
//! This module provides virtual camera integration with LED volumes, handling
//! lens profiles, frustum culling, and viewport synchronization for stage production.

use std::f32::consts::PI;

/// Virtual camera representation for LED stage volumes
#[derive(Debug, Clone)]
pub struct VirtualCamera {
    pub position: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    pub fov_degrees: f32,
    pub near_plane: f32,
    pub far_plane: f32,
    pub aspect_ratio: f32,
}

impl VirtualCamera {
    /// Create a new virtual camera
    pub fn new(
        position: [f32; 3],
        target: [f32; 3],
        fov_degrees: f32,
        aspect_ratio: f32,
    ) -> Self {
        VirtualCamera {
            position,
            target,
            up: [0.0, 1.0, 0.0],
            fov_degrees,
            near_plane: 0.1,
            far_plane: 1000.0,
            aspect_ratio,
        }
    }

    /// Get camera view matrix components
    pub fn get_view_matrix(&self) -> [[f32; 4]; 4] {
        // Simplified view matrix calculation
        let forward = [
            self.target[0] - self.position[0],
            self.target[1] - self.position[1],
            self.target[2] - self.position[2],
        ];

        let len = (forward[0] * forward[0] + forward[1] * forward[1] + forward[2] * forward[2]).sqrt();
        let forward = [forward[0] / len, forward[1] / len, forward[2] / len];

        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [-self.position[0], -self.position[1], -self.position[2], 1.0],
        ]
    }

    /// Get projection matrix
    pub fn get_projection_matrix(&self) -> [[f32; 4]; 4] {
        let fov_rad = self.fov_degrees * PI / 180.0;
        let f = 1.0 / (fov_rad / 2.0).tan();
        let near = self.near_plane;
        let far = self.far_plane;

        [
            [f / self.aspect_ratio, 0.0, 0.0, 0.0],
            [0.0, f, 0.0, 0.0],
            [0.0, 0.0, (far + near) / (near - far), -1.0],
            [0.0, 0.0, (2.0 * far * near) / (near - far), 0.0],
        ]
    }

    /// Update camera position
    pub fn set_position(&mut self, position: [f32; 3]) {
        self.position = position;
    }

    /// Look at target
    pub fn look_at(&mut self, target: [f32; 3]) {
        self.target = target;
    }
}

/// Lens profile for camera rendering
#[derive(Debug, Clone)]
pub struct LensProfile {
    pub name: String,
    pub focal_length_mm: f32,
    pub sensor_width_mm: f32,
    pub sensor_height_mm: f32,
    pub distortion_k1: f32,
    pub distortion_k2: f32,
    pub vignette_intensity: f32,
}

impl LensProfile {
    /// Create a new lens profile
    pub fn new(
        name: String,
        focal_length_mm: f32,
        sensor_width_mm: f32,
        sensor_height_mm: f32,
    ) -> Self {
        LensProfile {
            name,
            focal_length_mm,
            sensor_width_mm,
            sensor_height_mm,
            distortion_k1: 0.0,
            distortion_k2: 0.0,
            vignette_intensity: 0.0,
        }
    }

    /// Calculate effective FOV for given camera
    pub fn calculate_fov(&self, camera_aspect_ratio: f32) -> f32 {
        let angle = 2.0 * ((self.sensor_width_mm / 2.0) / self.focal_length_mm).atan();
        angle * 180.0 / PI
    }

    /// Apply lens distortion to coordinates
    pub fn apply_distortion(&self, x: f32, y: f32) -> [f32; 2] {
        let r_sq = x * x + y * y;
        let distortion_factor = 1.0 + self.distortion_k1 * r_sq + self.distortion_k2 * r_sq * r_sq;
        [x * distortion_factor, y * distortion_factor]
    }

    /// Get vignette factor for position
    pub fn get_vignette_factor(&self, x: f32, y: f32) -> f32 {
        let dist_sq = x * x + y * y;
        (1.0 - dist_sq * self.vignette_intensity).max(0.0)
    }
}

/// 3D bounding volume for frustum culling
#[derive(Debug, Clone)]
pub struct Frustum {
    pub planes: [Plane; 6],
}

#[derive(Debug, Clone, Copy)]
pub struct Plane {
    pub normal: [f32; 3],
    pub distance: f32,
}

impl Plane {
    /// Test if point is on positive side of plane
    pub fn test_point(&self, point: [f32; 3]) -> bool {
        let dot = self.normal[0] * point[0] + self.normal[1] * point[1] + self.normal[2] * point[2];
        dot + self.distance >= 0.0
    }

    /// Test if sphere intersects plane
    pub fn test_sphere(&self, center: [f32; 3], radius: f32) -> bool {
        let dot = self.normal[0] * center[0] + self.normal[1] * center[1] + self.normal[2] * center[2];
        (dot + self.distance).abs() <= radius
    }
}

impl Frustum {
    /// Create frustum from camera matrices
    pub fn from_matrices(
        view: &[[f32; 4]; 4],
        projection: &[[f32; 4]; 4],
    ) -> Self {
        // Simplified frustum creation - in production would compute proper planes
        Frustum {
            planes: [
                Plane { normal: [1.0, 0.0, 0.0], distance: 0.0 },
                Plane { normal: [-1.0, 0.0, 0.0], distance: 0.0 },
                Plane { normal: [0.0, 1.0, 0.0], distance: 0.0 },
                Plane { normal: [0.0, -1.0, 0.0], distance: 0.0 },
                Plane { normal: [0.0, 0.0, 1.0], distance: 0.0 },
                Plane { normal: [0.0, 0.0, -1.0], distance: 0.0 },
            ],
        }
    }

    /// Test if point is in frustum
    pub fn contains_point(&self, point: [f32; 3]) -> bool {
        self.planes.iter().all(|plane| plane.test_point(point))
    }

    /// Test if sphere is in frustum
    pub fn intersects_sphere(&self, center: [f32; 3], radius: f32) -> bool {
        self.planes.iter().all(|plane| plane.test_sphere(center, radius))
    }

    /// Test if AABB is in frustum
    pub fn intersects_aabb(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        for plane in &self.planes {
            let closest = [
                if plane.normal[0] > 0.0 { min[0] } else { max[0] },
                if plane.normal[1] > 0.0 { min[1] } else { max[1] },
                if plane.normal[2] > 0.0 { min[2] } else { max[2] },
            ];
            if !plane.test_point(closest) {
                return false;
            }
        }
        true
    }
}

/// Camera tracking for LED volume synchronization
#[derive(Debug, Clone)]
pub struct CameraTracker {
    pub camera_id: String,
    pub current_camera: VirtualCamera,
    pub lens_profile: LensProfile,
    pub frustum: Frustum,
    pub position_history: Vec<[f32; 3]>,
    pub max_history_size: usize,
}

impl CameraTracker {
    /// Create new camera tracker
    pub fn new(camera_id: String, camera: VirtualCamera, lens: LensProfile) -> Self {
        let view = camera.get_view_matrix();
        let proj = camera.get_projection_matrix();
        let frustum = Frustum::from_matrices(&view, &proj);

        CameraTracker {
            camera_id,
            current_camera: camera,
            lens_profile: lens,
            frustum,
            position_history: Vec::new(),
            max_history_size: 300,
        }
    }

    /// Update camera position and track history
    pub fn update_position(&mut self, new_position: [f32; 3]) {
        self.current_camera.set_position(new_position);
        self.position_history.push(new_position);

        if self.position_history.len() > self.max_history_size {
            self.position_history.remove(0);
        }

        self.update_frustum();
    }

    /// Update frustum based on current camera
    pub fn update_frustum(&mut self) {
        let view = self.current_camera.get_view_matrix();
        let proj = self.current_camera.get_projection_matrix();
        self.frustum = Frustum::from_matrices(&view, &proj);
    }

    /// Get camera velocity
    pub fn get_velocity(&self) -> Option<[f32; 3]> {
        if self.position_history.len() < 2 {
            return None;
        }
        let last = self.position_history[self.position_history.len() - 1];
        let prev = self.position_history[self.position_history.len() - 2];
        Some([last[0] - prev[0], last[1] - prev[1], last[2] - prev[2]])
    }

    /// Predict future position
    pub fn predict_position(&self, frames_ahead: usize) -> Option<[f32; 3]> {
        let velocity = self.get_velocity()?;
        let current = self.current_camera.position;
        Some([
            current[0] + velocity[0] * frames_ahead as f32,
            current[1] + velocity[1] * frames_ahead as f32,
            current[2] + velocity[2] * frames_ahead as f32,
        ])
    }
}

/// Perform frustum culling on renderables
pub fn frustum_culling(
    frustum: &Frustum,
    objects: &[[f32; 3]; 3],
) -> Vec<usize> {
    let mut visible = Vec::new();
    for (i, obj) in objects.iter().enumerate() {
        if frustum.contains_point(*obj) {
            visible.push(i);
        }
    }
    visible
}

/// Synchronize viewport with LED volume
pub fn viewport_sync(
    camera: &VirtualCamera,
    volume_dimensions: [f32; 3],
) -> ViewportSync {
    ViewportSync {
        view_matrix: camera.get_view_matrix(),
        projection_matrix: camera.get_projection_matrix(),
        volume_coverage: calculate_volume_coverage(camera, volume_dimensions),
        requires_adjustment: false,
    }
}

/// Result of viewport synchronization
#[derive(Debug, Clone)]
pub struct ViewportSync {
    pub view_matrix: [[f32; 4]; 4],
    pub projection_matrix: [[f32; 4]; 4],
    pub volume_coverage: f32,
    pub requires_adjustment: bool,
}

fn calculate_volume_coverage(camera: &VirtualCamera, dimensions: [f32; 3]) -> f32 {
    let dist_x = (camera.position[0] - camera.target[0]).abs();
    let dist_y = (camera.position[1] - camera.target[1]).abs();
    let dist_z = (camera.position[2] - camera.target[2]).abs();

    let coverage_x = (dimensions[0] / (dist_x + 0.1)).min(1.0);
    let coverage_y = (dimensions[1] / (dist_y + 0.1)).min(1.0);
    let coverage_z = (dimensions[2] / (dist_z + 0.1)).min(1.0);

    (coverage_x + coverage_y + coverage_z) / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_virtual_camera_creation() {
        let camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        assert_eq!(camera.position, [0.0, 0.0, 10.0]);
        assert_eq!(camera.target, [0.0, 0.0, 0.0]);
        assert_eq!(camera.fov_degrees, 60.0);
    }

    #[test]
    fn test_virtual_camera_set_position() {
        let mut camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        camera.set_position([5.0, 5.0, 15.0]);
        assert_eq!(camera.position, [5.0, 5.0, 15.0]);
    }

    #[test]
    fn test_virtual_camera_look_at() {
        let mut camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        camera.look_at([5.0, 5.0, 5.0]);
        assert_eq!(camera.target, [5.0, 5.0, 5.0]);
    }

    #[test]
    fn test_lens_profile_creation() {
        let lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        assert_eq!(lens.name, "50mm");
        assert_eq!(lens.focal_length_mm, 50.0);
    }

    #[test]
    fn test_lens_profile_fov_calculation() {
        let lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        let fov = lens.calculate_fov(1.78);
        assert!(fov > 0.0 && fov < 180.0);
    }

    #[test]
    fn test_lens_distortion_no_distortion() {
        let lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        let [x, y] = lens.apply_distortion(0.5, 0.5);
        assert_eq!(x, 0.5);
        assert_eq!(y, 0.5);
    }

    #[test]
    fn test_lens_distortion_with_k1() {
        let mut lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        lens.distortion_k1 = 0.1;
        let [x, y] = lens.apply_distortion(0.5, 0.5);
        assert!(x > 0.5 && y > 0.5);
    }

    #[test]
    fn test_lens_vignette_at_center() {
        let lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        let vignette = lens.get_vignette_factor(0.0, 0.0);
        assert_eq!(vignette, 1.0);
    }

    #[test]
    fn test_lens_vignette_at_edge() {
        let mut lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        lens.vignette_intensity = 0.5;
        let vignette = lens.get_vignette_factor(1.0, 1.0);
        assert!(vignette < 1.0 && vignette >= 0.0);
    }

    #[test]
    fn test_plane_test_point_positive() {
        let plane = Plane { normal: [0.0, 0.0, 1.0], distance: 0.0 };
        assert!(plane.test_point([0.0, 0.0, 1.0]));
    }

    #[test]
    fn test_plane_test_point_negative() {
        let plane = Plane { normal: [0.0, 0.0, 1.0], distance: -1.0 };
        assert!(!plane.test_point([0.0, 0.0, 0.0]));
    }

    #[test]
    fn test_plane_test_sphere() {
        let plane = Plane { normal: [0.0, 0.0, 1.0], distance: 0.0 };
        assert!(plane.test_sphere([0.0, 0.0, 1.0], 0.5));
    }

    #[test]
    fn test_frustum_contains_point() {
        let frustum = Frustum {
            planes: [
                Plane { normal: [1.0, 0.0, 0.0], distance: 0.0 },
                Plane { normal: [-1.0, 0.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 1.0, 0.0], distance: 0.0 },
                Plane { normal: [0.0, -1.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 0.0, 1.0], distance: 0.0 },
                Plane { normal: [0.0, 0.0, -1.0], distance: 10.0 },
            ],
        };
        assert!(frustum.contains_point([5.0, 5.0, 5.0]));
    }

    #[test]
    fn test_frustum_excludes_point() {
        let frustum = Frustum {
            planes: [
                Plane { normal: [1.0, 0.0, 0.0], distance: 0.0 },
                Plane { normal: [-1.0, 0.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 1.0, 0.0], distance: 0.0 },
                Plane { normal: [0.0, -1.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 0.0, 1.0], distance: 0.0 },
                Plane { normal: [0.0, 0.0, -1.0], distance: 10.0 },
            ],
        };
        assert!(!frustum.contains_point([11.0, 5.0, 5.0]));
    }

    #[test]
    fn test_camera_tracker_creation() {
        let camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        let lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        let tracker = CameraTracker::new("cam0".to_string(), camera, lens);
        assert_eq!(tracker.camera_id, "cam0");
        assert_eq!(tracker.position_history.len(), 0);
    }

    #[test]
    fn test_camera_tracker_update_position() {
        let camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        let lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        let mut tracker = CameraTracker::new("cam0".to_string(), camera, lens);
        tracker.update_position([5.0, 5.0, 15.0]);
        assert_eq!(tracker.current_camera.position, [5.0, 5.0, 15.0]);
        assert_eq!(tracker.position_history.len(), 1);
    }

    #[test]
    fn test_camera_tracker_velocity() {
        let camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        let lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        let mut tracker = CameraTracker::new("cam0".to_string(), camera, lens);
        tracker.update_position([1.0, 0.0, 0.0]);
        tracker.update_position([2.0, 0.0, 0.0]);
        let velocity = tracker.get_velocity();
        assert!(velocity.is_some());
        let [vx, vy, vz] = velocity.unwrap();
        assert_eq!(vx, 1.0);
        assert_eq!(vy, 0.0);
        assert_eq!(vz, 0.0);
    }

    #[test]
    fn test_camera_tracker_predict_position() {
        let camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        let lens = LensProfile::new("50mm".to_string(), 50.0, 36.0, 24.0);
        let mut tracker = CameraTracker::new("cam0".to_string(), camera, lens);
        tracker.update_position([1.0, 0.0, 0.0]);
        tracker.update_position([2.0, 0.0, 0.0]);
        let predicted = tracker.predict_position(5);
        assert!(predicted.is_some());
        let [px, py, pz] = predicted.unwrap();
        assert_eq!(px, 7.0); // 2.0 + 1.0 * 5
    }

    #[test]
    fn test_viewport_sync() {
        let camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        let sync = viewport_sync(&camera, [100.0, 100.0, 100.0]);
        assert!(sync.volume_coverage > 0.0);
    }

    #[test]
    fn test_frustum_culling() {
        let frustum = Frustum {
            planes: [
                Plane { normal: [1.0, 0.0, 0.0], distance: 0.0 },
                Plane { normal: [-1.0, 0.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 1.0, 0.0], distance: 0.0 },
                Plane { normal: [0.0, -1.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 0.0, 1.0], distance: 0.0 },
                Plane { normal: [0.0, 0.0, -1.0], distance: 10.0 },
            ],
        };
        let objects = [
            [5.0, 5.0, 5.0],
            [15.0, 5.0, 5.0],
            [2.0, 2.0, 2.0],
        ];
        let visible = frustum_culling(&frustum, &objects);
        assert!(visible.contains(&0));
        assert!(visible.contains(&2));
        assert!(!visible.contains(&1));
    }

    #[test]
    fn test_camera_view_matrix() {
        let camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        let view = camera.get_view_matrix();
        assert_eq!(view[3][0], -0.0);
        assert_eq!(view[3][1], -0.0);
        assert_eq!(view[3][2], -10.0);
    }

    #[test]
    fn test_camera_projection_matrix() {
        let camera = VirtualCamera::new([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], 60.0, 1.78);
        let proj = camera.get_projection_matrix();
        assert!(proj[0][0] > 0.0);
        assert!(proj[1][1] > 0.0);
    }

    #[test]
    fn test_frustum_intersects_sphere() {
        let frustum = Frustum {
            planes: [
                Plane { normal: [1.0, 0.0, 0.0], distance: 0.0 },
                Plane { normal: [-1.0, 0.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 1.0, 0.0], distance: 0.0 },
                Plane { normal: [0.0, -1.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 0.0, 1.0], distance: 0.0 },
                Plane { normal: [0.0, 0.0, -1.0], distance: 10.0 },
            ],
        };
        assert!(frustum.intersects_sphere([5.0, 5.0, 5.0], 2.0));
    }

    #[test]
    fn test_frustum_intersects_aabb() {
        let frustum = Frustum {
            planes: [
                Plane { normal: [1.0, 0.0, 0.0], distance: 0.0 },
                Plane { normal: [-1.0, 0.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 1.0, 0.0], distance: 0.0 },
                Plane { normal: [0.0, -1.0, 0.0], distance: 10.0 },
                Plane { normal: [0.0, 0.0, 1.0], distance: 0.0 },
                Plane { normal: [0.0, 0.0, -1.0], distance: 10.0 },
            ],
        };
        assert!(frustum.intersects_aabb([4.0, 4.0, 4.0], [6.0, 6.0, 6.0]));
    }
}
