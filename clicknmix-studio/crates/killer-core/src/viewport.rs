//! K Studios GPU viewport, phase 1 (2026-12-27, Sai: "start cheyu").
//!
//! The editor viewport logic that sits in front of the GPU
//! renderer: orbit/pan/zoom/fly navigation, front/side/top/persp
//! views, frame-selected, screen-ray picking (sphere + triangle),
//! transform gizmo drag math, shading/overlay state, and adaptive
//! resolution scaling from measured frame time. This is the real
//! navigation code the kore-studio `studio-viewport-nav`
//! placeholder was missing; the wgpu device layer consumes
//! `view_projection()` + the draw staging in `killer-render::gpu`.
//! Killer-first: `studio.viewport(yaw, pitch, distance, target_y)`.

use crate::camera::lens_fov_degrees;
use crate::math::{Mat4, Vec3};
use crate::scene::Camera;

/// View matrix (world -> camera), right-handed, camera looks -Z.
/// Column-major, matches wgpu uniform layout.
pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    let f = (target - eye).normalize();
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    Mat4 { cols: [
        [s.x, u.x, -f.x, 0.0],
        [s.y, u.y, -f.y, 0.0],
        [s.z, u.z, -f.z, 0.0],
        [-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0],
    ]}
}

/// Perspective projection, wgpu clip space (z in 0..1).
pub fn perspective(fov_degrees: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_degrees.to_radians() * 0.5).tan();
    let a = aspect.max(0.01);
    Mat4 { cols: [
        [f / a, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, far / (near - far), -1.0],
        [0.0, 0.0, near * far / (near - far), 0.0],
    ]}
}

/// Orthographic projection (front/side/top drafting views), wgpu z.
pub fn orthographic(half_height: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let (hh, hw) = (half_height.max(0.01), half_height.max(0.01) * aspect.max(0.01));
    Mat4 { cols: [
        [1.0 / hw, 0.0, 0.0, 0.0],
        [0.0, 1.0 / hh, 0.0, 0.0],
        [0.0, 0.0, 1.0 / (near - far), 0.0],
        [0.0, 0.0, near / (near - far), 1.0],
    ]}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewPreset { Perspective, Front, Side, Top }

/// Orbit viewport camera: yaw/pitch around a target, like Maya's
/// tumble/pan/dolly. Pitch is clamped off the poles so the view
/// never flips; distance is clamped so you cannot dolly inside
/// the near plane or lose the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportCamera {
    pub target: Vec3,
    pub yaw: f32,        // radians around Y
    pub pitch: f32,      // radians, + = above target
    pub distance: f32,
    pub lens_mm: f32,
    pub near: f32,
    pub far: f32,
    pub orthographic: bool,
    pub ortho_half_height: f32,
}
impl Default for ViewportCamera {
    fn default() -> Self {
        Self { target: Vec3::new(0.0, 1.6, 0.0), yaw: 0.0, pitch: 0.14,
               distance: 8.0, lens_mm: 35.0, near: 0.1, far: 200.0,
               orthographic: false, ortho_half_height: 3.0 }
    }
}
impl ViewportCamera {
    pub fn position(&self) -> Vec3 {
        let cp = self.pitch.cos();
        self.target + Vec3::new(
            self.yaw.sin() * cp, self.pitch.sin(), self.yaw.cos() * cp,
        ) * self.distance
    }
    pub fn forward(&self) -> Vec3 { (self.target - self.position()).normalize() }
    pub fn right(&self) -> Vec3 {
        let r = self.forward().cross(Vec3::Y);
        if r.length() < 1e-4 { Vec3::new(1.0, 0.0, 0.0) } else { r.normalize() }
    }
    pub fn up(&self) -> Vec3 { self.right().cross(self.forward()).normalize() }
    pub fn fov_degrees(&self) -> f32 { lens_fov_degrees(self.lens_mm) }

    /// Tumble: drag pixels -> orbit. 200px ~ 1 radian feels Maya-like.
    pub fn orbit(&mut self, dx_px: f32, dy_px: f32) {
        self.yaw -= dx_px * 0.005;
        self.pitch = (self.pitch + dy_px * 0.005)
            .clamp(-1.45, 1.45); // ~83 deg, never pole-flip
    }
    /// Track/pan: drag moves the target in the camera plane,
    /// scaled by distance so far scenes pan faster (screen-true).
    pub fn pan(&mut self, dx_px: f32, dy_px: f32, viewport_height_px: f32) {
        let world_per_px = 2.0 * self.distance
            * (self.fov_degrees().to_radians() * 0.5).tan()
            / viewport_height_px.max(1.0);
        self.target = self.target
            - self.right() * (dx_px * world_per_px)
            + self.up() * (dy_px * world_per_px);
    }
    /// Dolly: scroll steps, exponential so it never crosses zero.
    pub fn zoom(&mut self, scroll_steps: f32) {
        if self.orthographic {
            self.ortho_half_height = (self.ortho_half_height
                * (-scroll_steps * 0.12).exp()).clamp(0.05, 100.0);
        } else {
            self.distance = (self.distance
                * (-scroll_steps * 0.12).exp()).clamp(0.3, 120.0);
        }
    }
    /// Fly move (WASD-style): forward/right/up amounts in world units;
    /// target and eye move together (distance preserved).
    pub fn fly(&mut self, forward: f32, right: f32, up: f32) {
        self.target = self.target + self.forward() * forward
            + self.right() * right + Vec3::Y * up;
    }
    /// Frame bounds (F key): target the centre, distance fits the
    /// bounding sphere in both axes for the given aspect.
    pub fn frame_bounds(&mut self, lo: Vec3, hi: Vec3, aspect: f32) {
        self.target = (lo + hi) * 0.5;
        let radius = ((hi - lo).length() * 0.5).max(0.05);
        let half_fov = (self.fov_degrees().to_radians() * 0.5).tan();
        let fit_h = radius / half_fov;
        let fit_w = radius / (half_fov * aspect.max(0.1));
        self.distance = (fit_h.max(fit_w) * 1.15).clamp(0.3, 120.0);
        self.ortho_half_height = radius * 1.15;
    }
    pub fn set_view(&mut self, preset: ViewPreset) {
        match preset {
            ViewPreset::Perspective => { self.orthographic = false;
                self.yaw = 0.6; self.pitch = 0.35; }
            ViewPreset::Front => { self.orthographic = true;
                self.yaw = 0.0; self.pitch = 0.0; }
            ViewPreset::Side => { self.orthographic = true;
                self.yaw = std::f32::consts::FRAC_PI_2; self.pitch = 0.0; }
            ViewPreset::Top => { self.orthographic = true;
                self.yaw = 0.0; self.pitch = 1.45; }
        }
    }
    pub fn view_matrix(&self) -> Mat4 {
        // Near-top view: Y-up look_at degenerates, use -Z as up.
        let up_hint = if self.pitch.abs() > 1.35 {
            Vec3::new(0.0, 0.0, -1.0)
        } else { Vec3::Y };
        look_at(self.position(), self.target, up_hint)
    }
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        if self.orthographic {
            orthographic(self.ortho_half_height, aspect, -self.far, self.far)
        } else {
            perspective(self.fov_degrees(), aspect, self.near, self.far)
        }
    }
    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        self.projection_matrix(aspect) * self.view_matrix()
    }
    /// Hand the viewport camera to the existing renderer/scene.
    pub fn to_camera(&self) -> Camera {
        let mut cam = Camera { position: self.position(), target: self.target,
            fov_degrees: self.fov_degrees(), lens_mm: self.lens_mm,
            focus_distance: self.distance, aperture: 0.0 };
        cam.set_lens(self.lens_mm);
        cam
    }
    /// Screen NDC (-1..1, y up) -> world picking ray.
    pub fn ray_from_ndc(&self, ndc_x: f32, ndc_y: f32, aspect: f32) -> Ray {
        let half_h = (self.fov_degrees().to_radians() * 0.5).tan();
        let dir = (self.forward()
            + self.right() * (ndc_x * half_h * aspect)
            + self.up() * (ndc_y * half_h)).normalize();
        Ray { origin: self.position(), direction: dir }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray { pub origin: Vec3, pub direction: Vec3 }
impl Ray {
    /// Nearest positive hit distance on a sphere, if any.
    pub fn hit_sphere(&self, center: Vec3, radius: f32) -> Option<f32> {
        let oc = self.origin - center;
        let b = oc.dot(self.direction);
        let c = oc.dot(oc) - radius * radius;
        let disc = b * b - c;
        if disc < 0.0 { return None; }
        let t = -b - disc.sqrt();
        if t > 0.0 { Some(t) } else {
            let t2 = -b + disc.sqrt();
            if t2 > 0.0 { Some(t2) } else { None }
        }
    }
    /// Möller–Trumbore triangle hit distance.
    pub fn hit_triangle(&self, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
        let (e1, e2) = (b - a, c - a);
        let p = self.direction.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-8 { return None; }
        let inv = 1.0 / det;
        let tv = self.origin - a;
        let u = tv.dot(p) * inv;
        if !(0.0..=1.0).contains(&u) { return None; }
        let q = tv.cross(e1);
        let v = self.direction.dot(q) * inv;
        if v < 0.0 || u + v > 1.0 { return None; }
        let t = e2.dot(q) * inv;
        if t > 1e-6 { Some(t) } else { None }
    }
}

/// Pick the nearest named bounding sphere along a ray (viewport
/// click selection before per-triangle refinement).
pub fn pick_spheres<'a>(ray: &Ray, items: &[(&'a str, Vec3, f32)])
    -> Option<(&'a str, f32)> {
    items.iter()
        .filter_map(|(name, center, radius)|
            ray.hit_sphere(*center, *radius).map(|t| (*name, t)))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoMode { Translate, Rotate, Scale }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoAxis { X, Y, Z, Free }
impl GizmoAxis {
    pub fn vector(&self) -> Vec3 {
        match self {
            GizmoAxis::X => Vec3::new(1.0, 0.0, 0.0),
            GizmoAxis::Y => Vec3::Y,
            GizmoAxis::Z => Vec3::new(0.0, 0.0, 1.0),
            GizmoAxis::Free => Vec3::ZERO,
        }
    }
}

/// Gizmo drag -> world translation. Axis-constrained drags project
/// the screen drag onto the axis' screen direction, so pulling
/// along the drawn arrow moves the object along that axis only —
/// the core manipulator math every DCC viewport needs.
pub fn gizmo_translate(cam: &ViewportCamera, axis: GizmoAxis,
                       dx_px: f32, dy_px: f32, viewport_height_px: f32) -> Vec3 {
    let world_per_px = 2.0 * cam.distance
        * (cam.fov_degrees().to_radians() * 0.5).tan()
        / viewport_height_px.max(1.0);
    if axis == GizmoAxis::Free {
        return cam.right() * (dx_px * world_per_px)
            - cam.up() * (dy_px * world_per_px);
    }
    let a = axis.vector();
    // Axis in screen space (x right, y down like pixel drags).
    let screen = (a.dot(cam.right()), -a.dot(cam.up()));
    let len2 = screen.0 * screen.0 + screen.1 * screen.1;
    if len2 < 1e-6 { return Vec3::ZERO; } // axis pointing at camera
    let along_px = (dx_px * screen.0 + dy_px * screen.1) / len2.sqrt();
    a * (along_px * world_per_px / len2.sqrt().max(0.2))
}
/// Gizmo rotate drag -> radians around the chosen axis.
pub fn gizmo_rotate(dx_px: f32) -> f32 { dx_px * 0.01 }
/// Gizmo scale drag -> uniform factor (never zero/negative).
pub fn gizmo_scale(dx_px: f32) -> f32 { (dx_px * 0.005).exp().clamp(0.05, 20.0) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadingMode { Wireframe, Solid, Material, Rendered }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavAction { Orbit, Pan, Zoom }

/// Editor viewport state: camera + shading + overlays + selection
/// + redraw scheduling + adaptive resolution from frame time.
/// The GPU layer renders only when `needs_redraw` (battery/heat),
/// and drops internal resolution before it drops frame rate.
#[derive(Clone, Debug)]
pub struct Viewport {
    pub camera: ViewportCamera,
    pub shading: ShadingMode,
    pub show_grid: bool,
    pub show_axes: bool,
    pub gizmo_mode: GizmoMode,
    pub selection: Option<String>,
    pub needs_redraw: bool,
    /// Internal render scale 0.4..1.0 (adaptive quality).
    pub resolution_scale: f32,
    pub frame_ms_ema: f32,
    pub frames_rendered: u64,
}
impl Default for Viewport {
    fn default() -> Self {
        Self { camera: ViewportCamera::default(), shading: ShadingMode::Material,
               show_grid: true, show_axes: true, gizmo_mode: GizmoMode::Translate,
               selection: None, needs_redraw: true, resolution_scale: 1.0,
               frame_ms_ema: 16.0, frames_rendered: 0 }
    }
}
impl Viewport {
    /// Mouse drag navigation; marks dirty only on real movement.
    pub fn drag(&mut self, action: NavAction, dx_px: f32, dy_px: f32,
                viewport_height_px: f32) {
        if dx_px == 0.0 && dy_px == 0.0 { return; }
        match action {
            NavAction::Orbit => self.camera.orbit(dx_px, dy_px),
            NavAction::Pan => self.camera.pan(dx_px, dy_px, viewport_height_px),
            NavAction::Zoom => self.camera.zoom(-dy_px * 0.02),
        }
        self.needs_redraw = true;
    }
    pub fn scroll(&mut self, steps: f32) {
        self.camera.zoom(steps);
        self.needs_redraw = true;
    }
    pub fn select(&mut self, name: Option<String>) {
        self.selection = name;
        self.needs_redraw = true;
    }
    /// Record a rendered frame; adapt internal resolution toward a
    /// 16.7ms (60fps) budget: slow frames shrink, fast frames
    /// recover toward full res. Returns the scale to render at.
    pub fn record_frame(&mut self, frame_ms: f32) -> f32 {
        self.frames_rendered += 1;
        self.needs_redraw = false;
        self.frame_ms_ema = self.frame_ms_ema * 0.85 + frame_ms.max(0.01) * 0.15;
        if self.frame_ms_ema > 20.0 {
            self.resolution_scale = (self.resolution_scale * 0.9).max(0.4);
        } else if self.frame_ms_ema < 12.0 {
            self.resolution_scale = (self.resolution_scale * 1.05).min(1.0);
        }
        self.resolution_scale
    }
    pub fn fps(&self) -> f32 { 1000.0 / self.frame_ms_ema.max(0.01) }
    /// Internal pixel size for a surface of w x h at current scale.
    pub fn internal_size(&self, w: u32, h: u32) -> (u32, u32) {
        (((w as f32 * self.resolution_scale) as u32).max(16),
         ((h as f32 * self.resolution_scale) as u32).max(16))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_pan_zoom_fly() {
        let mut cam = ViewportCamera::default();
        let start = cam.position();
        cam.orbit(100.0, 0.0);
        assert!((cam.position() - start).length() > 1.0);
        assert!((cam.position() - cam.target).length() - cam.distance < 1e-4);
        // Pitch clamp: drag far up, never flips past the pole.
        cam.orbit(0.0, 100_000.0);
        assert!(cam.pitch <= 1.45 && cam.position().y > cam.target.y);
        let before = cam.target;
        cam.pan(50.0, 0.0, 800.0);
        assert!((cam.target - before).length() > 0.01);
        let d = cam.distance;
        cam.zoom(3.0);
        assert!(cam.distance < d && cam.distance >= 0.3);
        cam.zoom(-10_000.0);
        assert!(cam.distance <= 120.0);
        cam.pitch = 0.0;
        let t = cam.target;
        cam.fly(1.0, 0.0, 0.5);
        assert!((cam.target - t).length() > 0.9);
    }

    #[test]
    fn frame_bounds_and_views() {
        let mut cam = ViewportCamera::default();
        cam.frame_bounds(Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 3.0, 1.0), 1.6);
        assert_eq!(cam.target, Vec3::new(0.0, 1.5, 0.0));
        assert!(cam.distance > 3.0 && cam.distance < 12.0, "{}", cam.distance);
        cam.set_view(ViewPreset::Front);
        assert!(cam.orthographic && cam.position().z > cam.target.z);
        cam.set_view(ViewPreset::Side);
        assert!(cam.position().x > cam.target.x);
        cam.set_view(ViewPreset::Top);
        assert!(cam.position().y > cam.target.y + 1.0);
        cam.set_view(ViewPreset::Perspective);
        assert!(!cam.orthographic);
        // View-projection maps the target inside clip space.
        let vp = cam.view_projection(1.6);
        let clip = vp.transform_point(cam.target);
        assert!(clip.x.abs() < 0.01 && clip.y.abs() < 0.01, "{clip:?}");
        let scene_cam = cam.to_camera();
        assert_eq!(scene_cam.target, cam.target);
    }

    #[test]
    fn picking_ray_sphere_triangle() {
        let cam = ViewportCamera::default();
        let ray = cam.ray_from_ndc(0.0, 0.0, 1.6);
        // Centre ray passes through the target.
        assert!(ray.hit_sphere(cam.target, 0.5).is_some());
        let items = [("AppleKing", cam.target, 1.0),
                     ("FarAway", Vec3::new(50.0, 50.0, 50.0), 1.0)];
        assert_eq!(pick_spheres(&ray, &items).unwrap().0, "AppleKing");
        let tri_ray = Ray { origin: Vec3::new(0.0, 0.0, 5.0),
                            direction: Vec3::new(0.0, 0.0, -1.0) };
        let hit = tri_ray.hit_triangle(
            Vec3::new(-1.0, -1.0, 0.0), Vec3::new(1.0, -1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0)).unwrap();
        assert!((hit - 5.0).abs() < 1e-4);
        assert!(tri_ray.hit_triangle(
            Vec3::new(2.0, 2.0, 0.0), Vec3::new(3.0, 2.0, 0.0),
            Vec3::new(2.0, 3.0, 0.0)).is_none());
    }

    #[test]
    fn gizmo_drag_math() {
        let cam = ViewportCamera::default(); // looking -Z, X is screen-right
        let move_x = gizmo_translate(&cam, GizmoAxis::X, 100.0, 0.0, 800.0);
        assert!(move_x.x > 0.1 && move_x.y.abs() < 1e-4 && move_x.z.abs() < 1e-4,
                "{move_x:?}");
        // Dragging perpendicular to the X arrow does not move X.
        let perp = gizmo_translate(&cam, GizmoAxis::X, 0.0, 100.0, 800.0);
        assert!(perp.length() < 0.01, "{perp:?}");
        let move_y = gizmo_translate(&cam, GizmoAxis::Y, 0.0, -100.0, 800.0);
        assert!(move_y.y > 0.1, "{move_y:?}");
        assert!(gizmo_rotate(100.0) > 0.9);
        assert!(gizmo_scale(100.0) > 1.4 && gizmo_scale(-100_000.0) >= 0.05);
    }

    #[test]
    fn viewport_adaptive_quality_and_dirty() {
        let mut vp = Viewport::default();
        assert!(vp.needs_redraw);
        vp.record_frame(16.0);
        assert!(!vp.needs_redraw && vp.frames_rendered == 1);
        vp.drag(NavAction::Orbit, 10.0, 0.0, 800.0);
        assert!(vp.needs_redraw);
        // Sustained slow frames shrink internal resolution (floor 0.4).
        for _ in 0..60 { vp.record_frame(40.0); }
        assert!(vp.resolution_scale <= 0.45, "{}", vp.resolution_scale);
        assert!(vp.fps() < 30.0);
        let (w, h) = vp.internal_size(1920, 1080);
        assert!(w < 1920 && h < 1080 && w >= 16);
        // Fast frames recover toward full resolution.
        for _ in 0..120 { vp.record_frame(4.0); }
        assert!(vp.resolution_scale > 0.9, "{}", vp.resolution_scale);
        vp.select(Some("AppleKing".into()));
        assert_eq!(vp.selection.as_deref(), Some("AppleKing"));
    }
}
