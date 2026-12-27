use glam::{Mat4, Quat, Vec3};

/// Viewport camera state for 3D view navigation
#[derive(Debug, Clone)]
pub struct ViewportCamera {
    /// Camera position in world space
    pub position: Vec3,
    /// Rotation as quaternion
    pub rotation: Quat,
    /// Camera target/focus point
    pub target: Vec3,
    /// Field of view in degrees
    pub fov: f32,
    /// Near plane distance
    pub near: f32,
    /// Far plane distance
    pub far: f32,
    /// Viewport width
    pub width: f32,
    /// Viewport height
    pub height: f32,
}

impl Default for ViewportCamera {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, 10.0),
            rotation: Quat::IDENTITY,
            target: Vec3::ZERO,
            fov: 45.0,
            near: 0.01,
            far: 10000.0,
            width: 1920.0,
            height: 1080.0,
        }
    }
}

impl ViewportCamera {
    /// Create a new viewport camera
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            ..Default::default()
        }
    }

    /// Orbit around target point
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32) {
        let direction = self.position - self.target;
        let distance = direction.length();

        // Convert to spherical coordinates
        let mut azimuth = direction.x.atan2(direction.z);
        let mut elevation = (direction.y / distance).asin();

        // Apply rotation
        azimuth += delta_x;
        elevation = (elevation + delta_y).clamp(-std::f32::consts::FRAC_PI_2 + 0.01, std::f32::consts::FRAC_PI_2 - 0.01);

        // Convert back to Cartesian
        self.position = self.target
            + Vec3::new(
                distance * elevation.cos() * azimuth.sin(),
                distance * elevation.sin(),
                distance * elevation.cos() * azimuth.cos(),
            );
    }

    /// Pan the camera (move target)
    pub fn pan(&mut self, delta_x: f32, delta_y: f32) {
        let direction = (self.target - self.position).normalize();
        let right = Vec3::Y.cross(direction).normalize();
        let up = direction.cross(right).normalize();

        self.target += right * delta_x + up * delta_y;
        self.position += right * delta_x + up * delta_y;
    }

    /// Dolly (zoom) the camera
    pub fn dolly(&mut self, delta: f32) {
        let direction = (self.target - self.position).normalize();
        let distance = (self.target - self.position).length();
        let new_distance = (distance - delta).max(0.1);

        self.position = self.target - direction * new_distance;
    }

    /// Frame selected objects with smooth zoom
    pub fn frame_selected(&mut self, bounding_min: Vec3, bounding_max: Vec3) {
        let center = (bounding_min + bounding_max) * 0.5;
        let size = bounding_max - bounding_min;
        let distance = size.length() / 2.0 / (self.fov.to_radians() * 0.5).tan();

        self.target = center;
        self.position = center + (self.position - center).normalize() * distance;
    }

    /// Fit all objects in view
    pub fn fit_to_view(&mut self, bounding_min: Vec3, bounding_max: Vec3) {
        let center = (bounding_min + bounding_max) * 0.5;
        let size = bounding_max - bounding_min;
        let distance = size.length() / 2.0 / (self.fov.to_radians() * 0.5).tan();

        self.target = center;
        self.position = center + Vec3::new(1.0, 1.0, 1.0).normalize() * distance;
    }

    /// Get view matrix
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.position, self.target, Vec3::Y)
    }

    /// Get projection matrix
    pub fn projection_matrix(&self) -> Mat4 {
        let aspect = self.width / self.height;
        Mat4::perspective_rh(self.fov.to_radians(), aspect, self.near, self.far)
    }

    /// Get view-projection matrix
    pub fn view_projection_matrix(&self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }

    /// Get camera forward direction
    pub fn forward(&self) -> Vec3 {
        (self.target - self.position).normalize()
    }

    /// Get camera right direction
    pub fn right(&self) -> Vec3 {
        self.forward().cross(Vec3::Y).normalize()
    }

    /// Get camera up direction
    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward()).normalize()
    }

    /// Set camera to look at target
    pub fn look_at(&mut self, eye: Vec3, target: Vec3, up: Vec3) {
        self.position = eye;
        self.target = target;
    }

    /// Get distance to target
    pub fn distance_to_target(&self) -> f32 {
        (self.target - self.position).length()
    }

    /// Set distance to target while maintaining direction
    pub fn set_distance(&mut self, distance: f32) {
        let direction = (self.target - self.position).normalize();
        self.position = self.target - direction * distance;
    }

    /// Resize viewport
    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width;
        self.height = height;
    }

    /// Set field of view
    pub fn set_fov(&mut self, fov: f32) {
        self.fov = fov.clamp(1.0, 179.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_camera() {
        let camera = ViewportCamera::default();
        assert_eq!(camera.position, Vec3::new(0.0, 0.0, 10.0));
        assert_eq!(camera.target, Vec3::ZERO);
        assert_eq!(camera.fov, 45.0);
    }

    #[test]
    fn test_new_camera() {
        let camera = ViewportCamera::new(1920.0, 1080.0);
        assert_eq!(camera.width, 1920.0);
        assert_eq!(camera.height, 1080.0);
    }

    #[test]
    fn test_orbit_right() {
        let mut camera = ViewportCamera::default();
        let initial_pos = camera.position;
        camera.orbit(0.5, 0.0);
        assert_ne!(camera.position, initial_pos);
        // Verify distance is preserved
        let initial_dist = initial_pos.length();
        let new_dist = camera.position.length();
        assert!((initial_dist - new_dist).abs() < 0.01);
    }

    #[test]
    fn test_orbit_up() {
        let mut camera = ViewportCamera::default();
        let initial_pos = camera.position;
        camera.orbit(0.0, 0.5);
        assert_ne!(camera.position, initial_pos);
        let initial_dist = initial_pos.length();
        let new_dist = camera.position.length();
        assert!((initial_dist - new_dist).abs() < 0.01);
    }

    #[test]
    fn test_pan_right() {
        let mut camera = ViewportCamera::default();
        let initial_target = camera.target;
        let initial_pos = camera.position;
        camera.pan(1.0, 0.0);
        assert_ne!(camera.target, initial_target);
        let distance_before = (initial_pos - initial_target).length();
        let distance_after = (camera.position - camera.target).length();
        assert!((distance_before - distance_after).abs() < 0.01);
    }

    #[test]
    fn test_pan_up() {
        let mut camera = ViewportCamera::default();
        let initial_target = camera.target;
        camera.pan(0.0, 1.0);
        assert_ne!(camera.target, initial_target);
    }

    #[test]
    fn test_dolly_forward() {
        let mut camera = ViewportCamera::default();
        let initial_distance = camera.distance_to_target();
        camera.dolly(1.0);
        let new_distance = camera.distance_to_target();
        assert!(new_distance < initial_distance);
    }

    #[test]
    fn test_dolly_backward() {
        let mut camera = ViewportCamera::default();
        let initial_distance = camera.distance_to_target();
        camera.dolly(-1.0);
        let new_distance = camera.distance_to_target();
        assert!(new_distance > initial_distance);
    }

    #[test]
    fn test_dolly_minimum_distance() {
        let mut camera = ViewportCamera::default();
        camera.dolly(100.0); // Large dolly forward
        let distance = camera.distance_to_target();
        assert!(distance >= 0.1);
    }

    #[test]
    fn test_frame_selected() {
        let mut camera = ViewportCamera::default();
        let min = Vec3::new(-5.0, -5.0, -5.0);
        let max = Vec3::new(5.0, 5.0, 5.0);
        camera.frame_selected(min, max);
        assert_eq!(camera.target, Vec3::ZERO);
        assert!(camera.distance_to_target() > 0.0);
    }

    #[test]
    fn test_frame_selected_offset() {
        let mut camera = ViewportCamera::default();
        let min = Vec3::new(10.0, 10.0, 10.0);
        let max = Vec3::new(20.0, 20.0, 20.0);
        camera.frame_selected(min, max);
        let center = (min + max) * 0.5;
        assert_eq!(camera.target, center);
    }

    #[test]
    fn test_fit_to_view() {
        let mut camera = ViewportCamera::default();
        let min = Vec3::new(-10.0, -10.0, -10.0);
        let max = Vec3::new(10.0, 10.0, 10.0);
        camera.fit_to_view(min, max);
        let center = (min + max) * 0.5;
        assert_eq!(camera.target, center);
    }

    #[test]
    fn test_view_matrix() {
        let camera = ViewportCamera::default();
        let view = camera.view_matrix();
        assert!(view.is_finite());
    }

    #[test]
    fn test_projection_matrix() {
        let camera = ViewportCamera::default();
        let proj = camera.projection_matrix();
        assert!(proj.is_finite());
    }

    #[test]
    fn test_view_projection_matrix() {
        let camera = ViewportCamera::default();
        let vp = camera.view_projection_matrix();
        assert!(vp.is_finite());
    }

    #[test]
    fn test_forward_direction() {
        let camera = ViewportCamera::default();
        let forward = camera.forward();
        assert!((forward.length() - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_right_direction() {
        let camera = ViewportCamera::default();
        let right = camera.right();
        assert!((right.length() - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_up_direction() {
        let camera = ViewportCamera::default();
        let up = camera.up();
        assert!((up.length() - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_direction_orthogonality() {
        let camera = ViewportCamera::default();
        let forward = camera.forward();
        let right = camera.right();
        let up = camera.up();

        assert!(forward.dot(right).abs() < 0.01);
        assert!(right.dot(up).abs() < 0.01);
        assert!(up.dot(forward).abs() < 0.01);
    }

    #[test]
    fn test_look_at() {
        let mut camera = ViewportCamera::default();
        let eye = Vec3::new(5.0, 5.0, 5.0);
        let target = Vec3::new(0.0, 0.0, 0.0);
        camera.look_at(eye, target, Vec3::Y);
        assert_eq!(camera.position, eye);
        assert_eq!(camera.target, target);
    }

    #[test]
    fn test_distance_to_target() {
        let camera = ViewportCamera::default();
        let distance = camera.distance_to_target();
        assert!((distance - 10.0).abs() < 0.01);
    }

    #[test]
    fn test_set_distance() {
        let mut camera = ViewportCamera::default();
        camera.set_distance(5.0);
        let distance = camera.distance_to_target();
        assert!((distance - 5.0).abs() < 0.01);
    }

    #[test]
    fn test_resize() {
        let mut camera = ViewportCamera::default();
        camera.resize(2560.0, 1440.0);
        assert_eq!(camera.width, 2560.0);
        assert_eq!(camera.height, 1440.0);
    }

    #[test]
    fn test_set_fov() {
        let mut camera = ViewportCamera::default();
        camera.set_fov(60.0);
        assert_eq!(camera.fov, 60.0);
    }

    #[test]
    fn test_set_fov_clamped_low() {
        let mut camera = ViewportCamera::default();
        camera.set_fov(0.5);
        assert_eq!(camera.fov, 1.0);
    }

    #[test]
    fn test_set_fov_clamped_high() {
        let mut camera = ViewportCamera::default();
        camera.set_fov(200.0);
        assert_eq!(camera.fov, 179.0);
    }

    #[test]
    fn test_orbit_elevation_clamp() {
        let mut camera = ViewportCamera::default();
        // Try to orbit to extreme elevation
        camera.orbit(0.0, 2.0);
        // Should be clamped below the pole
        assert!(camera.position.y < 10.0);
    }

    #[test]
    fn test_sequential_operations() {
        let mut camera = ViewportCamera::default();
        camera.orbit(0.3, 0.3);
        camera.pan(2.0, 1.0);
        camera.dolly(2.0);
        camera.set_fov(50.0);

        assert!(camera.view_matrix().is_finite());
        assert!(camera.projection_matrix().is_finite());
    }
}
