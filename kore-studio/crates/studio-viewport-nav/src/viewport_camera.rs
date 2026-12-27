use glam::{Mat4, Quat, Vec3};
#[derive(Debug, Clone)]
pub struct ViewportCamera {
    pub position: Vec3, pub rotation: Quat, pub target: Vec3, pub fov: f32,
    pub near: f32, pub far: f32, pub width: f32, pub height: f32,
}
impl Default for ViewportCamera {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, 10.0), rotation: Quat::IDENTITY,
            target: Vec3::ZERO, fov: 45.0, near: 0.01, far: 10000.0,
            width: 1920.0, height: 1080.0,
        }
    }
}
impl ViewportCamera {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height, ..Default::default() }
    }
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32) {
        let direction = self.position - self.target;
        let distance = direction.length();
        let mut azimuth = direction.x.atan2(direction.z);
        let mut elevation = (direction.y / distance).asin();
        azimuth += delta_x;
        elevation = (elevation + delta_y).clamp(-std::f32::consts::FRAC_PI_2 + 0.01, std::f32::consts::FRAC_PI_2 - 0.01);
        self.position = self.target + Vec3::new(
            distance * elevation.cos() * azimuth.sin(),
            distance * elevation.sin(),
            distance * elevation.cos() * azimuth.cos(),
        );
    }
    pub fn pan(&mut self, delta_x: f32, delta_y: f32) {
        let direction = (self.target - self.position).normalize();
        let right = Vec3::Y.cross(direction).normalize();
        let up = direction.cross(right).normalize();
        self.target += right * delta_x + up * delta_y;
        self.position += right * delta_x + up * delta_y;
    }
    pub fn dolly(&mut self, delta: f32) {
        let direction = (self.target - self.position).normalize();
        let distance = (self.target - self.position).length();
        let new_distance = (distance - delta).max(0.1);
        self.position = self.target - direction * new_distance;
    }
    pub fn frame_selected(&mut self, bounding_min: Vec3, bounding_max: Vec3) {
        let center = (bounding_min + bounding_max) * 0.5;
        let size = bounding_max - bounding_min;
        let distance = size.length() / 2.0 / (self.fov.to_radians() * 0.5).tan();
        self.target = center;
        self.position = center + (self.position - center).normalize() * distance;
    }
    pub fn fit_to_view(&mut self, bounding_min: Vec3, bounding_max: Vec3) {
        let center = (bounding_min + bounding_max) * 0.5;
        let size = bounding_max - bounding_min;
        let distance = size.length() / 2.0 / (self.fov.to_radians() * 0.5).tan();
        self.target = center;
        self.position = center + Vec3::new(1.0, 1.0, 1.0).normalize() * distance;
    }
    pub fn view_matrix(&self) -> Mat4 { Mat4::look_at_rh(self.position, self.target, Vec3::Y) }
    pub fn projection_matrix(&self) -> Mat4 {
        let aspect = self.width / self.height;
        Mat4::perspective_rh(self.fov.to_radians(), aspect, self.near, self.far)
    }
    pub fn view_projection_matrix(&self) -> Mat4 { self.projection_matrix() * self.view_matrix() }
    pub fn forward(&self) -> Vec3 { (self.target - self.position).normalize() }
    pub fn right(&self) -> Vec3 { self.forward().cross(Vec3::Y).normalize() }
    pub fn up(&self) -> Vec3 { self.right().cross(self.forward()).normalize() }
    pub fn look_at(&mut self, eye: Vec3, target: Vec3, _up: Vec3) { self.position = eye; self.target = target; }
    pub fn distance_to_target(&self) -> f32 { (self.target - self.position).length() }
    pub fn set_distance(&mut self, distance: f32) {
        let direction = (self.target - self.position).normalize();
        self.position = self.target - direction * distance;
    }
    pub fn resize(&mut self, width: f32, height: f32) { self.width = width; self.height = height; }
    pub fn set_fov(&mut self, fov: f32) { self.fov = fov.clamp(1.0, 179.0); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn test_default_camera() { let c = ViewportCamera::default(); assert_eq!(c.fov, 45.0); }
    #[test] fn test_new_camera() { let c = ViewportCamera::new(1920.0, 1080.0); assert_eq!(c.width, 1920.0); }
    #[test] fn test_orbit_right() { let mut c = ViewportCamera::default(); let p = c.position; c.orbit(0.5, 0.0); assert_ne!(c.position, p); }
    #[test] fn test_orbit_up() { let mut c = ViewportCamera::default(); let p = c.position; c.orbit(0.0, 0.5); assert_ne!(c.position, p); }
    #[test] fn test_pan_right() { let mut c = ViewportCamera::default(); let t = c.target; c.pan(1.0, 0.0); assert_ne!(c.target, t); }
    #[test] fn test_pan_up() { let mut c = ViewportCamera::default(); let t = c.target; c.pan(0.0, 1.0); assert_ne!(c.target, t); }
    #[test] fn test_dolly_forward() { let mut c = ViewportCamera::default(); let d = c.distance_to_target(); c.dolly(1.0); assert!(c.distance_to_target() < d); }
    #[test] fn test_dolly_backward() { let mut c = ViewportCamera::default(); let d = c.distance_to_target(); c.dolly(-1.0); assert!(c.distance_to_target() > d); }
    #[test] fn test_dolly_min() { let mut c = ViewportCamera::default(); c.dolly(100.0); assert!(c.distance_to_target() >= 0.1); }
    #[test] fn test_frame_selected() { let mut c = ViewportCamera::default(); c.frame_selected(Vec3::new(-5.0, -5.0, -5.0), Vec3::new(5.0, 5.0, 5.0)); assert_eq!(c.target, Vec3::ZERO); }
    #[test] fn test_fit_to_view() { let mut c = ViewportCamera::default(); c.fit_to_view(Vec3::new(-10.0, -10.0, -10.0), Vec3::new(10.0, 10.0, 10.0)); assert_eq!(c.target, Vec3::ZERO); }
    #[test] fn test_view_matrix() { let c = ViewportCamera::default(); assert!(c.view_matrix().is_finite()); }
    #[test] fn test_projection_matrix() { let c = ViewportCamera::default(); assert!(c.projection_matrix().is_finite()); }
    #[test] fn test_view_projection_matrix() { let c = ViewportCamera::default(); assert!(c.view_projection_matrix().is_finite()); }
    #[test] fn test_forward() { let c = ViewportCamera::default(); let f = c.forward(); assert!((f.length() - 1.0).abs() < 0.01); }
    #[test] fn test_right() { let c = ViewportCamera::default(); let r = c.right(); assert!((r.length() - 1.0).abs() < 0.01); }
    #[test] fn test_up() { let c = ViewportCamera::default(); let u = c.up(); assert!((u.length() - 1.0).abs() < 0.01); }
    #[test] fn test_orthogonal() { let c = ViewportCamera::default(); let f = c.forward(); let r = c.right(); let u = c.up(); assert!(f.dot(r).abs() < 0.01); }
    #[test] fn test_look_at() { let mut c = ViewportCamera::default(); c.look_at(Vec3::new(5.0, 5.0, 5.0), Vec3::ZERO, Vec3::Y); assert_eq!(c.position.x, 5.0); }
    #[test] fn test_distance() { let c = ViewportCamera::default(); assert!((c.distance_to_target() - 10.0).abs() < 0.01); }
    #[test] fn test_set_distance() { let mut c = ViewportCamera::default(); c.set_distance(5.0); assert!((c.distance_to_target() - 5.0).abs() < 0.01); }
    #[test] fn test_resize() { let mut c = ViewportCamera::default(); c.resize(2560.0, 1440.0); assert_eq!(c.width, 2560.0); }
    #[test] fn test_fov() { let mut c = ViewportCamera::default(); c.set_fov(60.0); assert_eq!(c.fov, 60.0); }
}
