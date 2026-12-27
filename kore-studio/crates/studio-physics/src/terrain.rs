//! Ground given by heights on a square grid.

use glam::{Vec2, Vec3};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct HeightField {
    /// Points along one side.
    pub side: usize,
    /// Rows along +Z, points along +X.
    pub heights: Arc<Vec<f32>>,
    /// Place of the first point.
    pub origin: Vec2,
    pub cell: f32,
}

impl HeightField {
    pub fn at(&self, x: usize, z: usize) -> f32 {
        self.heights[z * self.side + x]
    }

    /// Square under a place and the place within it; `None` outside.
    fn square(&self, x: f32, z: f32) -> Option<(usize, usize, f32, f32)> {
        let (u, v) = ((x - self.origin.x) / self.cell, (z - self.origin.y) / self.cell);
        let last = (self.side - 1) as f32;
        if !(0.0..=last).contains(&u) || !(0.0..=last).contains(&v) {
            return None;
        }
        let (i, j) = ((u as usize).min(self.side - 2), (v as usize).min(self.side - 2));
        Some((i, j, u - i as f32, v - j as f32))
    }

    /// Height and normal of the triangle at a place. Triangles are split from
    /// the corner with small x and z to the one with large x and z.
    pub fn sample(&self, x: f32, z: f32) -> Option<(f32, Vec3)> {
        let (i, j, u, v) = self.square(x, z)?;
        let (a, b) = (self.at(i, j), self.at(i + 1, j + 1));
        let (dx, dz, h) = if v > u {
            let c = self.at(i, j + 1);
            (b - c, c - a, a + v * (c - a) + u * (b - c))
        } else {
            let c = self.at(i + 1, j);
            (c - a, b - c, a + u * (c - a) + v * (b - c))
        };
        Some((h, Vec3::new(-dx, self.cell, -dz).normalize()))
    }

    /// Triangles that a circle seen from above may touch.
    pub(crate) fn triangles(&self, c: Vec3, r: f32, mut each: impl FnMut([Vec3; 3])) {
        let index = |v: f32| (v / self.cell).floor().clamp(0.0, (self.side - 2) as f32) as usize;
        let (x0, x1) = (index(c.x - r - self.origin.x), index(c.x + r - self.origin.x));
        let (z0, z1) = (index(c.z - r - self.origin.y), index(c.z + r - self.origin.y));
        let point = |i: usize, j: usize| {
            Vec3::new(self.origin.x + i as f32 * self.cell, self.at(i, j), self.origin.y + j as f32 * self.cell)
        };
        for j in z0..=z1 {
            for i in x0..=x1 {
                let (a, d) = (point(i, j), point(i + 1, j + 1));
                each([a, point(i, j + 1), d]);
                each([a, d, point(i + 1, j)]);
            }
        }
    }
}

/// Nearest point of a triangle (Ericson, Real-Time Collision Detection).
pub(crate) fn nearest_on_triangle(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let k = 1.0 / (va + vb + vc);
    a + ab * (vb * k) + ac * (vc * k)
}
