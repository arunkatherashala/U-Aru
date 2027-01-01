//! Sheets: cloth, leaves and paper as a smooth surface through rows of points,
//! with a thickness and round edges.

use crate::math::Vec3;
use crate::sculpture::{between, SculptureMesh};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    /// Rows from top to bottom with the same number of points each.
    pub rows: Vec<Vec<[f32; 3]>>,
    pub thick: f32,
    /// Pieces from one point to the next.
    pub detail: u32,
}

pub const DETAIL: (u32, u32) = (1, 32);
const MAX_SIDE: usize = 200;
const MAX_VERTICES: usize = 2_000_000;
/// Pieces of the round edge.
const EDGE: usize = 4;

fn vec(v: [f32; 3]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

impl Sheet {
    fn size(&self) -> (usize, usize) {
        let d = self.detail as usize;
        ((self.rows[0].len() - 1) * d + 1, (self.rows.len() - 1) * d + 1)
    }

    pub fn check(&self) -> Result<(), String> {
        let wide = self.rows.first().map_or(0, Vec::len);
        let good = |n: usize| (2..=MAX_SIDE).contains(&n);
        if !good(self.rows.len()) || !good(wide) || self.rows.iter().any(|r| r.len() != wide) {
            return Err(format!("2 to {MAX_SIDE} rows with the same number of points, 2 to {MAX_SIDE}"));
        }
        if !self.rows.iter().flatten().flatten().all(|v| v.is_finite() && v.abs() <= 1e4) {
            return Err("a place is not a usable number".into());
        }
        if !(1e-4..=10.0).contains(&self.thick) {
            return Err("thick must be 0.0001 to 10".into());
        }
        if !(DETAIL.0..=DETAIL.1).contains(&self.detail) {
            return Err(format!("detail must be {} to {}", DETAIL.0, DETAIL.1));
        }
        let (w, h) = self.size();
        if w * h * 2 > MAX_VERTICES {
            return Err("too many points for this detail".into());
        }
        Ok(())
    }

    pub fn mesh(&self) -> SculptureMesh {
        let steps = self.detail as usize;
        let (w, h) = self.size();
        // Exactly one point per step, even where points of the sheet coincide.
        let line = |points: &[[f32; 3]]| -> Vec<[f32; 3]> {
            (1..points.len())
                .flat_map(|i| {
                    let p = |k: usize| points[k.min(points.len() - 1)];
                    let four = [p(i.saturating_sub(2)), p(i - 1), p(i), p(i + 1)];
                    (0..steps).map(move |s| on_curve(&four, s as f32 / steps as f32))
                })
                .chain([points[points.len() - 1]])
                .collect()
        };
        let across: Vec<Vec<[f32; 3]>> = self.rows.iter().map(|r| line(r)).collect();
        let mut at = vec![[0.0; 3]; w * h];
        for x in 0..w {
            let down: Vec<[f32; 3]> = across.iter().map(|r| r[x]).collect();
            for (y, p) in line(&down).into_iter().enumerate() {
                at[y * w + x] = p;
            }
        }
        let p = |x: usize, y: usize| vec(at[y * w + x]);
        let mut normals = vec![Vec3::ZERO; w * h];
        for y in 0..h {
            for x in 0..w {
                let along = p((x + 1).min(w - 1), y) - p(x.saturating_sub(1), y);
                let down = p(x, (y + 1).min(h - 1)) - p(x, y.saturating_sub(1));
                let n = down.cross(along);
                normals[y * w + x] = if n.length() > 1e-12 { n.normalize() } else { Vec3::new(0.0, 0.0, 1.0) };
            }
        }
        let mut m = SculptureMesh::default();
        let half = self.thick * 0.5;
        let uv = |x: usize, y: usize| [x as f32 / (w - 1) as f32, y as f32 / (h - 1) as f32];
        let push = |m: &mut SculptureMesh, q: Vec3, n: Vec3, t: [f32; 2]| {
            m.positions.push([q.x, q.y, q.z]);
            m.normals.push([n.x, n.y, n.z]);
            m.uvs.push(t);
        };
        for side in [1.0, -1.0] {
            let first = m.positions.len() as u32;
            for y in 0..h {
                for x in 0..w {
                    let n = normals[y * w + x] * side;
                    push(&mut m, p(x, y) + n * half, n, uv(x, y));
                }
            }
            for y in 0..h as u32 - 1 {
                for x in 0..w as u32 - 1 {
                    let a = first + y * w as u32 + x;
                    let (b, c, d) = (a + 1, a + w as u32 + 1, a + w as u32);
                    m.indices.extend(if side > 0.0 { [a, d, c, a, c, b] } else { [a, c, d, a, b, c] });
                }
            }
        }
        // The edge, clockwise as seen from the front: top, right, bottom, left.
        let mut border: Vec<(usize, usize)> = (0..w - 1).map(|x| (x, 0)).collect();
        border.extend((0..h - 1).map(|y| (w - 1, y)));
        border.extend((1..w).rev().map(|x| (x, h - 1)));
        border.extend((1..h).rev().map(|y| (0, y)));
        let first = m.positions.len() as u32;
        let count = border.len();
        for i in 0..count {
            let (x, y) = border[i];
            let (before, after) = (border[(i + count - 1) % count], border[(i + 1) % count]);
            let n = normals[y * w + x];
            let out = n.cross(p(after.0, after.1) - p(before.0, before.1));
            let out = if out.length() > 1e-12 { out.normalize() } else { n };
            for k in 0..=EDGE {
                let a = std::f32::consts::PI * k as f32 / EDGE as f32;
                // The ends are exactly the points of both sides, so nothing gapes.
                let away = match k {
                    0 => n,
                    EDGE => n * -1.0,
                    _ => n * a.cos() + out * a.sin(),
                };
                push(&mut m, p(x, y) + away * half, away, uv(x, y));
            }
        }
        let wide = EDGE as u32 + 1;
        for i in 0..count as u32 {
            let j = (i + 1) % count as u32;
            for k in 0..EDGE as u32 {
                let (a, b) = (first + i * wide + k, first + j * wide + k);
                m.indices.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
        m
    }
}

fn on_curve(four: &[[f32; 3]; 4], t: f32) -> [f32; 3] {
    let [a, b, c, d] = *four;
    std::array::from_fn(|k| between(a[k], b[k], c[k], d[k], t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn wavy() -> Sheet {
        let row = |y: usize| (0..6).map(move |x| [x as f32 * 0.2, -(y as f32) * 0.3, (x as f32 * 1.7).sin() * 0.1 * y as f32]);
        Sheet { rows: (0..4).map(|y| row(y).collect()).collect(), thick: 0.02, detail: 5 }
    }

    #[test]
    fn a_sheet_is_closed_and_goes_through_its_points() {
        let s = wavy();
        s.check().unwrap();
        let m = s.mesh();
        let place = |i: u32| m.positions[i as usize].map(|v| (v * 1e5).round() as i64);
        let mut edges: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
        for t in m.indices.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (place(a), place(b));
                *edges.entry(if a < b { (a, b) } else { (b, a) }).or_default() += if a < b { 1 } else { -1 };
            }
        }
        assert_eq!(edges.values().filter(|n| **n != 0).count(), 0);
        for p in s.rows.iter().flatten() {
            let near = m.positions.iter().map(|q| (vec(*q) - vec(*p)).length()).fold(f32::INFINITY, f32::min);
            assert!((near - 0.01).abs() < 1e-3, "{near}");
        }
    }

    #[test]
    fn triangles_face_the_way_their_normals_do() {
        let m = wavy().mesh();
        let p = |i: u32| vec(m.positions[i as usize]);
        for t in m.indices.chunks_exact(3) {
            let face = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
            let n: Vec3 = t.iter().fold(Vec3::ZERO, |n, i| n + vec(m.normals[*i as usize]));
            assert!(face.dot(n) >= 0.0, "{t:?}");
        }
        // Rows from top to bottom and points from left to right face the viewer.
        assert!(m.normals[0][2] > 0.5);
    }

    #[test]
    fn mistakes_are_explained() {
        let e = |change: fn(&mut Sheet)| {
            let mut s = wavy();
            change(&mut s);
            s.check().unwrap_err()
        };
        assert!(e(|s| s.rows.truncate(1)).contains("rows"));
        assert!(e(|s| s.rows[1].truncate(3)).contains("same number"));
        assert!(e(|s| s.rows[1][1][1] = f32::NAN).contains("place"));
        assert!(e(|s| s.thick = 0.0).contains("thick"));
        assert!(e(|s| s.detail = 0).contains("detail"));
    }
}
