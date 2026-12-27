//! Convex solids.

use glam::{DMat3, DVec3, Mat3, Vec3};

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub normal: Vec3,
    /// `normal . p` of the points on the face.
    pub offset: f32,
    /// Corners, counter-clockwise from outside.
    pub corners: Vec<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub a: u16,
    pub b: u16,
    /// The faces on both sides.
    pub left: u16,
    pub right: u16,
}

/// A convex solid around its centre of mass, which is at the origin.
#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    pub vertices: Vec<Vec3>,
    pub faces: Vec<Face>,
    pub edges: Vec<Edge>,
    /// Where the centre of mass was in the points the hull was made from.
    pub center: Vec3,
    pub volume: f32,
    /// For density 1, around the centre of mass.
    pub inertia: Mat3,
    pub radius: f32,
}

/// Most corners a hull made from points can have.
const MAX_POINTS: usize = 40;

impl Hull {
    pub fn cuboid(half: Vec3) -> Hull {
        let h = half.max(Vec3::splat(1e-4));
        let points: Vec<Vec3> = (0..8)
            .map(|i| {
                let s = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
                Vec3::new(s(1), s(2), s(4)) * h
            })
            .collect();
        let loops = [[1, 3, 7, 5], [0, 4, 6, 2], [2, 6, 7, 3], [0, 1, 5, 4], [4, 5, 7, 6], [0, 2, 3, 1]];
        let loops: Vec<Vec<Vec3>> = loops.iter().map(|l| l.iter().map(|i| points[*i]).collect()).collect();
        Hull::from_loops(&loops).expect("a box is convex")
    }

    /// The convex hull of points; their box when they are flat or unusable.
    pub fn of_points(points: &[Vec3]) -> Hull {
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for p in points.iter().filter(|p| p.is_finite()) {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        if lo.x > hi.x {
            return Hull::cuboid(Vec3::splat(0.5));
        }
        let boxed = || {
            let mut h = Hull::cuboid((hi - lo) * 0.5);
            h.center = (hi + lo) * 0.5;
            h
        };
        hull_loops(&outermost(points), (hi - lo).length()).and_then(|l| Hull::from_loops(&l)).unwrap_or_else(boxed)
    }

    /// From closed faces with their corners counter-clockwise from outside.
    /// `None` when they do not close.
    pub fn from_loops(loops: &[Vec<Vec3>]) -> Option<Hull> {
        let size = loops.iter().flatten().fold(0.0f32, |s, p| s.max(p.abs().max_element()));
        let near = size.max(1e-6) * 1e-5;
        let mut vertices: Vec<Vec3> = Vec::new();
        let mut faces: Vec<Vec<u16>> = Vec::new();
        for l in loops {
            let mut corners: Vec<u16> = Vec::new();
            for p in l {
                let known = vertices.iter().position(|v| v.distance_squared(*p) <= near * near);
                let i = known.unwrap_or_else(|| {
                    vertices.push(*p);
                    vertices.len() - 1
                }) as u16;
                if corners.last() != Some(&i) && corners.first() != Some(&i) {
                    corners.push(i);
                }
            }
            if corners.len() >= 3 {
                faces.push(corners);
            }
        }
        // Every edge must be used once in each direction.
        let mut edges: Vec<Edge> = Vec::new();
        for (f, corners) in faces.iter().enumerate() {
            for (i, a) in corners.iter().enumerate() {
                let b = corners[(i + 1) % corners.len()];
                match edges.iter_mut().find(|e| (e.a, e.b) == (b, *a)) {
                    Some(e) if e.right == u16::MAX => e.right = f as u16,
                    _ => edges.push(Edge { a: *a, b, left: f as u16, right: u16::MAX }),
                }
            }
        }
        if faces.len() < 4 || edges.iter().any(|e| e.right == u16::MAX) {
            return None;
        }
        let (volume, center, inertia) = mass(&vertices, &faces)?;
        vertices.iter_mut().for_each(|v| *v -= center);
        let mut out = Vec::with_capacity(faces.len());
        for corners in faces {
            // Newell's method: right for thin faces too.
            let mut n = Vec3::ZERO;
            for (i, a) in corners.iter().enumerate() {
                let b = vertices[corners[(i + 1) % corners.len()] as usize];
                n += vertices[*a as usize].cross(b);
            }
            let normal = n.try_normalize()?;
            let offset = corners.iter().map(|c| normal.dot(vertices[*c as usize])).fold(f32::MIN, f32::max);
            out.push(Face { normal, offset, corners });
        }
        let radius = vertices.iter().map(|v| v.length()).fold(0.0, f32::max);
        Some(Hull { vertices, faces: out, edges, center, volume, inertia, radius })
    }

    /// The solid stretched along the axes.
    pub fn scaled(&self, s: Vec3) -> Hull {
        let flip = s.x * s.y * s.z < 0.0;
        let loops: Vec<Vec<Vec3>> = self
            .faces
            .iter()
            .map(|f| {
                let mut l: Vec<Vec3> =
                    f.corners.iter().map(|c| (self.vertices[*c as usize] + self.center) * s).collect();
                if flip {
                    l.reverse();
                }
                l
            })
            .collect();
        Hull::from_loops(&loops).unwrap_or_else(|| Hull::cuboid(Vec3::splat(self.radius)))
    }
}

/// Volume, centre of mass and inertia of a closed solid.
fn mass(vertices: &[Vec3], faces: &[Vec<u16>]) -> Option<(f32, Vec3, Mat3)> {
    let at = |i: u16| vertices[i as usize].as_dvec3();
    // Measured from a corner, which keeps numbers small far from the origin.
    let base = at(faces[0][0]);
    let (mut volume, mut first, mut second) = (0.0f64, DVec3::ZERO, DMat3::ZERO);
    for f in faces {
        let a = at(f[0]) - base;
        for w in f[1..].windows(2) {
            let (b, c) = (at(w[0]) - base, at(w[1]) - base);
            let det = a.dot(b.cross(c));
            volume += det / 6.0;
            first += (a + b + c) * det / 24.0;
            let s = a + b + c;
            let outer = |v: DVec3| DMat3::from_cols(v * v.x, v * v.y, v * v.z);
            second += (outer(a) + outer(b) + outer(c) + outer(s)) * (det / 120.0);
        }
    }
    if volume.is_nan() || volume <= 1e-15 {
        return None;
    }
    let c = first / volume;
    let about = second - DMat3::from_cols(c * c.x, c * c.y, c * c.z) * volume;
    let trace = about.x_axis.x + about.y_axis.y + about.z_axis.z;
    let inertia = DMat3::from_diagonal(DVec3::splat(trace)) - about;
    Some((volume as f32, (base + c).as_vec3(), inertia.as_mat3()))
}

/// Points that lie furthest out in some direction, at most [`MAX_POINTS`].
fn outermost(points: &[Vec3]) -> Vec<Vec3> {
    let mut distinct: Vec<Vec3> = Vec::new();
    for p in points.iter().filter(|p| p.is_finite()) {
        if distinct.len() <= MAX_POINTS && !distinct.contains(p) {
            distinct.push(*p);
        }
    }
    if distinct.len() <= MAX_POINTS {
        return distinct;
    }
    let mut out: Vec<Vec3> = Vec::new();
    for i in 0..MAX_POINTS {
        // Even directions on a sphere.
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / MAX_POINTS as f32;
        let (s, c) = (i as f32 * 2.399_963_2).sin_cos();
        let r = (1.0 - y * y).sqrt();
        let d = Vec3::new(c * r, y, s * r);
        let best =
            points.iter().copied().filter(|p| p.is_finite()).reduce(|a, b| if b.dot(d) > a.dot(d) { b } else { a });
        if let Some(p) = best.filter(|p| !out.contains(p)) {
            out.push(p);
        }
    }
    out
}

/// Every plane through three points with all others on one side is a face.
fn hull_loops(points: &[Vec3], size: f32) -> Option<Vec<Vec<Vec3>>> {
    let p: Vec<DVec3> = points.iter().map(|v| v.as_dvec3()).collect();
    let eps = f64::from(size.max(1e-6)) * 2e-6;
    let mut planes: Vec<(DVec3, f64)> = Vec::new();
    let mut loops = Vec::new();
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            for k in j + 1..p.len() {
                let n = (p[j] - p[i]).cross(p[k] - p[i]);
                if n.length() < eps * f64::from(size) {
                    continue;
                }
                let mut n = n.normalize();
                let mut d = n.dot(p[i]);
                if planes.iter().any(|(m, e)| [i, j, k].iter().all(|c| (m.dot(p[*c]) - e).abs() <= eps)) {
                    continue;
                }
                let (mut above, mut below) = (false, false);
                for q in &p {
                    let s = n.dot(*q) - d;
                    above |= s > eps;
                    below |= s < -eps;
                    if above && below {
                        break;
                    }
                }
                if above == below {
                    continue; // inside, or all points in one plane
                }
                if above {
                    (n, d) = (-n, -d);
                }
                planes.push((n, d));
                let on: Vec<Vec3> =
                    points.iter().zip(&p).filter(|(_, q)| (n.dot(**q) - d).abs() <= eps).map(|(v, _)| *v).collect();
                loops.push(ring(&on, n.as_vec3(), size * 1e-6));
            }
        }
    }
    (loops.len() >= 4).then_some(loops)
}

/// Points of a convex polygon in order around `n`, without those on its edges.
pub(crate) fn ring(points: &[Vec3], n: Vec3, eps: f32) -> Vec<Vec3> {
    let c = points.iter().sum::<Vec3>() / points.len().max(1) as f32;
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    let mut sorted: Vec<(f32, Vec3)> = points.iter().map(|p| ((*p - c).dot(v).atan2((*p - c).dot(u)), *p)).collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Vec3> = sorted.into_iter().map(|(_, p)| p).collect();
    out.dedup_by(|a, b| a.distance(*b) <= eps);
    // Corners turn left; others lie on an edge or inside.
    let mut i = 0;
    while out.len() > 3 && i < out.len() {
        let (a, b, c) = (out[(i + out.len() - 1) % out.len()], out[i], out[(i + 1) % out.len()]);
        let off = (b - a).cross(c - a).dot(n) / (c - a).length().max(1e-12);
        if off <= eps * 0.5 {
            out.remove(i);
            i = 0;
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_has_the_mass_of_the_formula() {
        let h = Hull::cuboid(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!((h.vertices.len(), h.faces.len(), h.edges.len()), (8, 6, 12));
        assert!((h.volume - 48.0).abs() < 1e-3);
        let want = Vec3::new(4.0 + 9.0, 1.0 + 9.0, 1.0 + 4.0) * 48.0 / 3.0;
        assert!((h.inertia.diagonal() - want).length() < 1e-2, "{:?}", h.inertia);
        for f in &h.faces {
            assert!(f.normal.dot(h.vertices[f.corners[0] as usize]) > 0.0, "outward");
        }
    }

    #[test]
    fn hull_of_points_drops_inner_ones_and_moves_to_the_centre() {
        let mut p: Vec<Vec3> = Hull::cuboid(Vec3::ONE).vertices.iter().map(|v| *v + Vec3::X * 5.0).collect();
        p.extend([Vec3::X * 5.0, Vec3::new(5.2, 1.0, 0.0), Vec3::new(5.0, 1.0, 1.0)]);
        let h = Hull::of_points(&p);
        assert_eq!((h.vertices.len(), h.faces.len()), (8, 6));
        assert!((h.center - Vec3::X * 5.0).length() < 1e-5 && (h.volume - 8.0).abs() < 1e-4);
        // Many points of a ball.
        let ball: Vec<Vec3> = (0..500)
            .map(|i| {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / 500.0;
                let (s, c) = (i as f32 * 2.4).sin_cos();
                Vec3::new(c * (1.0 - y * y).sqrt(), y, s * (1.0 - y * y).sqrt())
            })
            .collect();
        let h = Hull::of_points(&ball);
        assert!(h.vertices.len() > 20 && h.volume > 3.2 && h.volume < 4.19, "{} {}", h.vertices.len(), h.volume);
        // Flat and broken input still gives a solid.
        assert!(Hull::of_points(&[Vec3::ZERO, Vec3::X, Vec3::Z]).volume > 0.0);
        assert!(Hull::of_points(&[Vec3::NAN]).volume > 0.0);
    }
}
