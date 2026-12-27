//! Viewport camera: orbit, pan, zoom, framing and pick rays.
//!
//! Projection is right-handed with reversed, infinite depth (near = 1, far = 0).

use crate::{Aabb, CameraData, Lens};
use glam::{Mat4, Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray {
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }
}

/// Everything the renderer and the pick code need to know about a camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub view: Mat4,
    pub proj: Mat4,
    pub eye: Vec3,
    pub fov_y_degrees: f32,
    pub lens: Lens,
}

impl View {
    pub fn new(world: Mat4, camera: CameraData, aspect: f32) -> Self {
        // Ignore scale on camera nodes.
        let (_, r, eye) = world.to_scale_rotation_translation();
        let view = Mat4::from_rotation_translation(r, eye).inverse();
        let CameraData { fov_y_degrees, near, lens } = camera;
        View { view, proj: projection(fov_y_degrees, aspect, near), eye, fov_y_degrees, lens }
    }

    pub fn view_proj(&self) -> Mat4 {
        self.proj * self.view
    }

    /// Ray through a point given in 0..1 image coordinates (y down).
    pub fn ray(&self, uv: Vec2) -> Ray {
        let ndc = Vec3::new(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1.0);
        let near = self.view_proj().inverse().project_point3(ndc);
        Ray { origin: self.eye, dir: (near - self.eye).normalize() }
    }

    /// Image position (0..1, y down); `None` behind the camera.
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        let c = self.view_proj() * p.extend(1.0);
        (c.w > 1e-4).then(|| Vec2::new(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5))
    }

    pub fn forward(&self) -> Vec3 {
        -self.view.row(2).truncate()
    }

    /// World length that covers `fraction` of the image height at `p`.
    pub fn world_size_at(&self, p: Vec3, fraction: f32) -> f32 {
        let depth = (p - self.eye).dot(self.forward()).max(0.01);
        2.0 * depth / self.proj.y_axis.y * fraction
    }
}

fn projection(fov_y_degrees: f32, aspect: f32, near: f32) -> Mat4 {
    let f = 1.0 / (fov_y_degrees.to_radians() * 0.5).tan();
    Mat4::from_cols_array_2d(&[
        [f / aspect.max(1e-4), 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, 0.0, -1.0],
        [0.0, 0.0, near, 0.0],
    ])
}

/// The editor's own camera. It is not part of the project.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitCamera {
    pub target: Vec3,
    /// Radians around +Y; 0 looks along -Z.
    pub yaw: f32,
    /// Radians above the horizon.
    pub pitch: f32,
    pub distance: f32,
    pub fov_y_degrees: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        OrbitCamera { target: Vec3::new(0.0, 0.5, 0.0), yaw: 0.6, pitch: 0.42, distance: 7.0, fov_y_degrees: 40.0 }
    }
}

impl OrbitCamera {
    const MAX_PITCH: f32 = 1.553;

    pub fn eye(&self) -> Vec3 {
        let (sp, cp) = self.pitch.sin_cos();
        let (sy, cy) = self.yaw.sin_cos();
        self.target + Vec3::new(sy * cp, sp, cy * cp) * self.distance
    }

    pub fn world(&self) -> Mat4 {
        crate::Transform::looking_at(self.eye(), self.target).matrix()
    }

    pub fn view(&self, aspect: f32) -> View {
        let near = (self.distance * 0.01).clamp(0.005, 0.1);
        View::new(self.world(), CameraData { fov_y_degrees: self.fov_y_degrees, near, ..CameraData::default() }, aspect)
    }

    /// Turns by radians.
    pub fn orbit(&mut self, dyaw: f32, dpitch: f32) {
        self.yaw = (self.yaw + dyaw).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + dpitch).clamp(-Self::MAX_PITCH, Self::MAX_PITCH);
    }

    /// Moves the target so the scene follows the pointer. `delta` is a fraction
    /// of the image height.
    pub fn pan(&mut self, delta: Vec2) {
        let m = self.world();
        let span = 2.0 * self.distance * (self.fov_y_degrees.to_radians() * 0.5).tan();
        self.target += (m.y_axis.truncate() * delta.y - m.x_axis.truncate() * delta.x) * span;
    }

    /// `factor` < 1 moves closer.
    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(0.05, 5000.0);
    }

    pub fn frame(&mut self, b: &Aabb) {
        if b.is_empty() {
            return;
        }
        self.target = b.center();
        let half = (self.fov_y_degrees.to_radians() * 0.5).sin();
        self.distance = (b.radius().max(0.05) / half * 1.1).clamp(0.05, 5000.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_and_projection_agree() {
        let v = OrbitCamera::default().view(1.6);
        for uv in [Vec2::new(0.5, 0.5), Vec2::new(0.1, 0.9), Vec2::new(0.8, 0.2)] {
            let p = v.ray(uv).at(4.0);
            assert!((v.project(p).unwrap() - uv).length() < 1e-4);
        }
        assert!(v.project(v.eye - v.forward()).is_none());
    }

    #[test]
    fn target_stays_in_the_middle() {
        let mut c = OrbitCamera::default();
        c.orbit(1.0, 0.3);
        c.zoom(0.5);
        assert!((c.view(1.0).project(c.target).unwrap() - Vec2::splat(0.5)).length() < 1e-4);
        c.orbit(0.0, 99.0);
        assert!(c.view(1.0).view.is_finite());
    }

    #[test]
    fn pan_follows_the_pointer() {
        let mut c = OrbitCamera::default();
        let p = c.target;
        c.pan(Vec2::new(0.2, -0.1));
        let uv = c.view(1.0).project(p).unwrap();
        assert!((uv - Vec2::new(0.7, 0.4)).length() < 1e-3, "{uv}");
    }

    #[test]
    fn framing_fits_the_box() {
        let mut c = OrbitCamera::default();
        let b = Aabb { min: Vec3::new(10.0, 0.0, -3.0), max: Vec3::new(14.0, 6.0, 3.0) };
        c.frame(&b);
        let v = c.view(1.0);
        for i in 0..8 {
            let s = |k: usize, a: f32, z: f32| if i & k == 0 { a } else { z };
            let uv =
                v.project(Vec3::new(s(1, b.min.x, b.max.x), s(2, b.min.y, b.max.y), s(4, b.min.z, b.max.z))).unwrap();
            assert!(uv.min_element() >= 0.0 && uv.max_element() <= 1.0, "{uv}");
        }
    }
}
