//! Shadow maps: perspective maps for lamps (one for a spot or area light, six
//! for a point light) and up to four maps by distance for a sun.

use studio_core::glam::{Mat4, Vec3, Vec4};
use studio_core::view::View;
use studio_core::{Aabb, LightKind};

pub const LOCAL_SIZE: u32 = 1024;
pub const LOCAL_LAYERS: usize = 16;
pub const LOCAL_NEAR: f32 = 0.05;
/// The cascades share the sun's map as four tiles.
pub const TILE: u32 = 2048;
/// Pixels around a cube face that repeat its neighbours, for soft edges.
const BORDER: f32 = 24.0;

pub fn corners(b: &Aabb) -> Vec<Vec3> {
    if b.is_empty() {
        return Vec::new();
    }
    let pick = |i: usize, bit: usize, lo: f32, hi: f32| if i & bit == 0 { lo } else { hi };
    (0..8)
        .map(|i| Vec3::new(pick(i, 1, b.min.x, b.max.x), pick(i, 2, b.min.y, b.max.y), pick(i, 4, b.min.z, b.max.z)))
        .collect()
}

pub struct Local<'a> {
    pub place: Vec3,
    pub aim: Vec3,
    pub up: Vec3,
    pub kind: LightKind,
    pub cone: f32,
    pub corners: &'a [Vec3],
}

pub struct Maps {
    pub maps: Vec<Mat4>,
    pub near: f32,
    pub far: f32,
}

impl Local<'_> {
    pub fn maps(&self, near: f32) -> Maps {
        let far = self.corners.iter().map(|c| c.distance(self.place)).fold(near * 4.0, f32::max) * 1.02;
        let map = |dir, up, tan| perspective(self.place, dir, up, tan, near, far);
        let maps = match self.kind {
            LightKind::Point => {
                let size = LOCAL_SIZE as f32;
                let tan = size / (size - 2.0 * BORDER);
                [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z]
                    .into_iter()
                    .map(|d| map(d, if d.y == 0.0 { Vec3::Y } else { Vec3::Z }, tan))
                    .collect()
            }
            LightKind::Area => vec![map(self.aim, self.up, 2.75)],
            _ => vec![map(self.aim, self.up, (self.cone * 0.5).to_radians().tan() * 1.03)],
        };
        Maps { maps, near, far }
    }
}

/// Looks along `dir`; depth 0 at `near`, 1 at `far`.
fn perspective(eye: Vec3, dir: Vec3, up: Vec3, tan: f32, near: f32, far: f32) -> Mat4 {
    let right = dir.cross(up).try_normalize().unwrap_or_else(|| dir.any_orthonormal_vector());
    let up = right.cross(dir);
    let k = far / (far - near);
    let row = |v: Vec3, scale: f32, add: f32| (v * scale).extend(add - v.dot(eye) * scale);
    let depth = row(dir, 1.0, 0.0);
    Mat4::from_cols(row(right, 1.0 / tan, 0.0), row(up, 1.0 / tan, 0.0), depth * k - Vec4::W * (near * k), depth)
        .transpose()
}

/// False when the ball lies outside of what the map shows. Balls in front of
/// a sun's map still count: they throw shadows into it.
pub fn reaches(map: &Mat4, center: Vec3, radius: f32) -> bool {
    let (x, y, w) = (map.row(0), map.row(1), map.row(3));
    let c = center.extend(1.0);
    // Planes of the four sides, and for lamps the one through the lamp.
    let sides = [w + x, w - x, w + y, w - y].iter().all(|p| p.dot(c) >= -radius * p.truncate().length());
    sides && (w.truncate() == Vec3::ZERO || w.dot(c) >= -radius)
}

pub struct Cascades {
    pub maps: [Mat4; 4],
    pub far: [f32; 4],
    /// Size of one pixel of the map in metres.
    pub texel: [f32; 4],
    pub depth_per_metre: f32,
}

/// Splits the visible depth of the scene; each part gets a map that holds the
/// ball around it. Its place moves in whole pixels, so shadows do not crawl.
pub fn cascades(dir: Vec3, view: &View, bounds: &Aabb, count: usize) -> Cascades {
    let ahead = view.forward();
    let farthest = corners(bounds).iter().map(|c| (*c - view.eye).dot(ahead)).fold(1.0, f32::max);
    let first = view.proj.w_axis.z.max(0.2).min(farthest * 0.5);
    let (tan_x, tan_y) = (1.0 / view.proj.x_axis.x, 1.0 / view.proj.y_axis.y);
    // Half diagonal of the view per metre of distance.
    let side = tan_x.hypot(tan_y);
    let split = |i: usize| {
        let u = i as f32 / count as f32;
        let even = first + (farthest - first) * u;
        let by_ratio = first * (farthest / first).powf(u);
        by_ratio * 0.8 + even * 0.2
    };
    let up = if dir.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
    let right = dir.cross(up).normalize();
    let up = right.cross(dir);
    let depth = 2.0 * bounds.radius().max(0.1) * 1.01;
    let start = dir.dot(bounds.center()) - depth * 0.5;
    let mut out = Cascades { maps: [Mat4::IDENTITY; 4], far: [0.0; 4], texel: [1.0; 4], depth_per_metre: 1.0 / depth };
    let mut from = 0.0;
    for i in 0..count {
        let to = split(i + 1);
        // Smallest ball around this part of the view.
        let middle = ((from + to) * 0.5 * (1.0 + side * side)).min(to);
        let radius = ((to - middle).hypot(to * side)).max((middle - from).hypot(from * side));
        // Room for the soft edge, and steps so that the size does not flicker.
        let radius = (radius * 1.02 * 16.0).ceil() / 16.0;
        let texel = 2.0 * radius / TILE as f32;
        let snap = |v: f32| (v / texel).round() * texel;
        let c = view.eye + ahead * middle;
        let (x, y) = (snap(right.dot(c)), snap(up.dot(c)));
        out.maps[i] = Mat4::from_cols(
            (right / radius).extend(-x / radius),
            (up / radius).extend(-y / radius),
            (dir / depth).extend(-start / depth),
            Vec4::W,
        )
        .transpose();
        (out.far[i], out.texel[i]) = (to, texel);
        from = to;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{CameraData, Transform};

    #[test]
    fn a_lamp_map_puts_its_axis_in_the_middle() {
        let eye = Vec3::new(1.0, 4.0, 2.0);
        for dir in [Vec3::NEG_Y, Vec3::new(0.3, -0.8, 0.5).normalize(), Vec3::X] {
            let up = if dir.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
            let m = perspective(eye, dir, up, 0.5, 0.1, 20.0);
            for d in [0.1, 3.0, 20.0] {
                let c = m * (eye + dir * d).extend(1.0);
                let want = 20.0 / 19.9 * (1.0 - 0.1 / d);
                assert!((c.w - d).abs() < 1e-4 && c.x.abs() < 1e-4 && (c.z / c.w - want).abs() < 1e-4, "{c}");
            }
            let edge = m * (eye + dir * 4.0 + dir.any_orthonormal_vector() * 2.0).extend(1.0);
            assert!((edge.truncate().truncate().length() / edge.w - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn only_what_a_map_shows_is_drawn() {
        let m = perspective(Vec3::ZERO, Vec3::X, Vec3::Y, 1.0, 0.1, 20.0);
        assert!(reaches(&m, Vec3::new(5.0, 0.0, 0.0), 0.1) && reaches(&m, Vec3::new(5.0, 5.9, 0.0), 1.0));
        assert!(!reaches(&m, Vec3::new(5.0, 7.0, 0.0), 1.0) && !reaches(&m, Vec3::new(-5.0, 0.0, 0.0), 1.0));
        assert!(reaches(&m, Vec3::new(-0.5, 0.0, 0.0), 1.0));
    }

    #[test]
    fn l8_cascades_hold_their_part_of_the_view() {
        let world = Transform::looking_at(Vec3::new(0.0, 2.0, 5.0), Vec3::new(3.0, 0.0, -90.0)).matrix();
        let view = View::new(world, CameraData::default(), 1.78);
        let b = Aabb { min: Vec3::new(-100.0, 0.0, -100.0), max: Vec3::new(100.0, 8.0, 100.0) };
        let c = cascades(Vec3::new(-0.4, -0.7, 0.3).normalize(), &view, &b, 4);
        assert!(c.far.windows(2).all(|w| w[0] < w[1]) && c.texel.windows(2).all(|w| w[0] < w[1]), "{:?}", c.far);
        let mut from = 0.1;
        for i in 0..4 {
            for d in [from, c.far[i]] {
                for (x, y) in [(-1.0, -1.0), (1.0, 1.0), (1.0, -1.0), (0.0, 0.0)] {
                    let clip = Vec3::new(x, y, 0.1 / d);
                    let p = view.view_proj().inverse().project_point3(clip);
                    let q = c.maps[i].transform_point3(p);
                    assert!(q.x.abs() <= 1.0 && q.y.abs() <= 1.0, "cascade {i}, {d} m: {q}");
                }
            }
            from = c.far[i];
        }
    }
}
