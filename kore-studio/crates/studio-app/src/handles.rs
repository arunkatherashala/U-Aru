//! Gizmo handles on the screen: their shapes and which one is under the pointer.
//! All positions are in points inside the picture, y down.

use studio_core::gizmo::{Handle, Mode};
use studio_core::glam::{Vec2, Vec3};
use studio_core::view::View;

/// Gizmo arm length in points.
const ARM: f32 = 92.0;
const GRAB: f32 = 8.0;

pub struct Handles {
    pub mode: Mode,
    pub origin: Vec3,
    pub axes: [Vec3; 3],
    /// World length of an arm.
    pub size: f32,
    view: View,
    picture: Vec2,
}

impl Handles {
    pub fn new(mode: Mode, origin: Vec3, axes: [Vec3; 3], view: View, picture: Vec2) -> Handles {
        let size = view.world_size_at(origin, ARM / picture.y.max(1.0));
        Handles { mode, origin, axes, size, view, picture }
    }

    fn point(&self, p: Vec3) -> Option<Vec2> {
        self.view.project(p).map(|uv| uv * self.picture)
    }

    pub fn center(&self) -> Option<Vec2> {
        self.point(self.origin)
    }

    /// Arm of an axis (move and scale); hidden when seen end-on.
    pub fn arm(&self, i: usize) -> Option<[Vec2; 2]> {
        let at = |s: f32| self.point(self.origin + self.axes[i] * self.size * s);
        let arm = [at(0.12)?, at(1.0)?];
        (arm[0].distance(arm[1]) > 6.0).then_some(arm)
    }

    /// Small square between the two other axes (move).
    pub fn square(&self, i: usize) -> Option<[Vec2; 4]> {
        let (u, v) = (self.axes[(i + 1) % 3] * self.size, self.axes[(i + 2) % 3] * self.size);
        let at = |a: f32, b: f32| self.point(self.origin + u * a + v * b);
        let q = [at(0.3, 0.3)?, at(0.5, 0.3)?, at(0.5, 0.5)?, at(0.3, 0.5)?];
        let area = (q[2] - q[0]).perp_dot(q[3] - q[1]).abs();
        (area > 60.0).then_some(q)
    }

    /// Ring around an axis (rotate): the pieces that face the viewer.
    pub fn ring(&self, i: usize) -> Vec<[Vec2; 2]> {
        const STEPS: usize = 72;
        let (u, v) = (self.axes[(i + 1) % 3], self.axes[(i + 2) % 3]);
        let to_eye = (self.view.eye - self.origin).normalize_or_zero();
        let at = |k: usize| {
            let (s, c) = (k as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos();
            u * c + v * s
        };
        (0..STEPS)
            .filter_map(|k| {
                let (a, b) = (at(k), at(k + 1));
                // The slack closes the ring when it is seen face-on.
                if (a + b).dot(to_eye) < -0.05 {
                    return None;
                }
                Some([self.point(self.origin + a * self.size)?, self.point(self.origin + b * self.size)?])
            })
            .collect()
    }

    pub fn hit(&self, p: Vec2) -> Option<Handle> {
        if self.mode == Mode::Scale && self.center()?.distance(p) < GRAB + 3.0 {
            return Some(Handle::Uniform);
        }
        if self.mode == Mode::Move {
            if let Some(i) = (0..3).find(|i| self.square(*i).is_some_and(|q| inside(&q, p))) {
                return Some(Handle::Plane(i));
            }
        }
        (0..3)
            .filter_map(|i| {
                let d = match self.mode {
                    Mode::Rotate => self.ring(i).iter().map(|s| distance(s, p)).fold(f32::INFINITY, f32::min),
                    _ => distance(&self.arm(i)?, p),
                };
                (d < GRAB).then_some((d, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| Handle::Axis(i))
    }
}

fn distance([a, b]: &[Vec2; 2], p: Vec2) -> f32 {
    let d = *b - *a;
    let t = ((p - *a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
    p.distance(*a + d * t)
}

fn inside(q: &[Vec2; 4], p: Vec2) -> bool {
    let sides = (0..4).map(|i| (q[(i + 1) % 4] - q[i]).perp_dot(p - q[i]));
    let positive = sides.clone().filter(|s| *s > 0.0).count();
    positive == 4 || positive == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::view::OrbitCamera;

    fn handles(mode: Mode) -> Handles {
        let view = OrbitCamera::default().view(1.5);
        Handles::new(mode, Vec3::new(0.0, 0.5, 0.0), [Vec3::X, Vec3::Y, Vec3::Z], view, Vec2::new(900.0, 600.0))
    }

    #[test]
    fn every_drawn_handle_can_be_grabbed() {
        for mode in [Mode::Move, Mode::Scale] {
            let h = handles(mode);
            for i in 0..3 {
                let [a, b] = h.arm(i).unwrap();
                assert_eq!(h.hit(a.lerp(b, 0.9)), Some(Handle::Axis(i)), "{mode:?} {i}");
            }
        }
        let h = handles(Mode::Move);
        for i in 0..3 {
            let q = h.square(i).unwrap();
            assert_eq!(h.hit((q[0] + q[2]) * 0.5), Some(Handle::Plane(i)));
        }
        let h = handles(Mode::Scale);
        assert_eq!(h.hit(h.center().unwrap()), Some(Handle::Uniform));
        let h = handles(Mode::Rotate);
        for i in 0..3 {
            assert!(h.ring(i).iter().any(|s| h.hit((s[0] + s[1]) * 0.5) == Some(Handle::Axis(i))));
        }
        assert_eq!(h.hit(Vec2::new(5.0, 5.0)), None);
    }

    #[test]
    fn the_gizmo_keeps_its_size_on_screen() {
        for distance in [2.0, 40.0] {
            let c = OrbitCamera { distance, ..OrbitCamera::default() };
            let h =
                Handles::new(Mode::Move, c.target, [Vec3::X, Vec3::Y, Vec3::Z], c.view(1.0), Vec2::new(600.0, 600.0));
            let up = h.arm(1).unwrap();
            assert!((up[1] - h.center().unwrap()).length() > ARM * 0.7);
            assert!((up[1] - h.center().unwrap()).length() < ARM * 1.3);
        }
    }
}
