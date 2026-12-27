//! Ray picking against the visible meshes.

use crate::view::Ray;
use crate::{Aabb, MeshData, NodeId, NodeKind, Project};
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub node: NodeId,
    /// Distance along the ray (ray directions are unit length).
    pub distance: f32,
    pub point: Vec3,
}

/// Nearest visible surface hit by the ray.
pub fn pick(p: &Project, ray: Ray) -> Option<Hit> {
    let mut best: Option<Hit> = None;
    for v in p.scene().walk().into_iter().filter(|v| v.visible) {
        let Some(NodeKind::Mesh { mesh, .. }) = p.scene().get(v.id).map(|n| n.kind) else { continue };
        let asset = &p.meshes()[&mesh];
        if v.world.determinant().abs() < 1e-20 {
            continue; // flattened to nothing
        }
        let inv = v.world.inverse();
        // The local direction is not normalised, so distances stay in world units.
        let local = Ray { origin: inv.transform_point3(ray.origin), dir: inv.transform_vector3(ray.dir) };
        let limit = best.map_or(f32::INFINITY, |b| b.distance);
        if !hits_box(&local, &asset.aabb, limit) {
            continue;
        }
        if let Some(t) = hit_mesh(&local, &asset.data, limit) {
            best = Some(Hit { node: v.id, distance: t, point: ray.at(t) });
        }
    }
    best
}

fn hits_box(r: &Ray, b: &Aabb, limit: f32) -> bool {
    let (mut near, mut far) = (0.0f32, limit);
    for i in 0..3 {
        let (o, d) = (r.origin[i], r.dir[i]);
        if d.abs() < 1e-12 {
            if o < b.min[i] || o > b.max[i] {
                return false;
            }
            continue;
        }
        let (a, c) = ((b.min[i] - o) / d, (b.max[i] - o) / d);
        near = near.max(a.min(c));
        far = far.min(a.max(c));
    }
    // Slack keeps flat meshes (zero-thickness boxes) pickable.
    near <= far + near.abs() * 1e-4 + 1e-5
}

/// Two-sided Moeller-Trumbore over all triangles.
fn hit_mesh(r: &Ray, m: &MeshData, limit: f32) -> Option<f32> {
    let mut best = limit;
    let p = |i: u32| Vec3::from(m.positions[i as usize]);
    for t in m.indices.chunks_exact(3) {
        let a = p(t[0]);
        let (e1, e2) = (p(t[1]) - a, p(t[2]) - a);
        let h = r.dir.cross(e2);
        let det = e1.dot(h);
        if det == 0.0 {
            continue;
        }
        let f = 1.0 / det;
        let s = r.origin - a;
        let u = f * s.dot(h);
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = s.cross(e1);
        let v = f * r.dir.dot(q);
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let d = f * e2.dot(q);
        if d > 0.0 && d < best {
            best = d;
        }
    }
    (best < limit).then_some(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::heavy_project;
    use crate::testkit::sample_project;
    use crate::{Command, Transform};

    fn down(x: f32, z: f32) -> Ray {
        Ray { origin: Vec3::new(x, 10.0, z), dir: Vec3::NEG_Y }
    }

    #[test]
    fn picks_the_nearest_and_skips_hidden() {
        let mut p = sample_project("t");
        let hit = pick(&p, down(-0.9, 0.0)).unwrap();
        assert_eq!(hit.node, NodeId(2));
        assert!((hit.distance - 9.0).abs() < 1e-3);
        Command::SetVisible { node: NodeId(2), to: false }.apply(&mut p).unwrap();
        let hit = pick(&p, down(-0.9, 0.0)).unwrap();
        assert_eq!(hit.node, NodeId(1), "the flat floor below");
        assert!((hit.distance - 10.0).abs() < 1e-3);
        assert!(pick(&p, down(100.0, 0.0)).is_none());
    }

    #[test]
    fn distance_is_in_world_units_under_scale() {
        let mut p = sample_project("t");
        let to = Transform { scale: Vec3::new(2.0, 4.0, 2.0), ..Transform::at(Vec3::new(3.0, 2.0, 0.0)) };
        Command::SetTransform { node: NodeId(2), to }.apply(&mut p).unwrap();
        let hit = pick(&p, down(3.0, 0.0)).unwrap();
        assert!((hit.distance - 6.0).abs() < 1e-3 && (hit.point.y - 4.0).abs() < 1e-3);
    }

    /// Reference: every triangle in world space, solved by plane + edge tests.
    fn slow_pick(p: &Project, r: Ray) -> Option<f32> {
        let mut best = None::<f32>;
        for v in p.scene().walk() {
            let NodeKind::Mesh { mesh, .. } = p.scene().get(v.id).unwrap().kind else { continue };
            let d = &p.meshes()[&mesh].data;
            let pts: Vec<Vec3> = d.positions.iter().map(|q| v.world.transform_point3(Vec3::from(*q))).collect();
            for t in d.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|k| pts[t[k] as usize]);
                let n = (b - a).cross(c - a);
                let s = (a - r.origin).dot(n) / r.dir.dot(n);
                let q = r.at(s);
                let inside = [(a, b), (b, c), (c, a)].iter().all(|(x, y)| (*y - *x).cross(q - *x).dot(n) >= 0.0);
                if s > 0.0 && inside && best.is_none_or(|b| s < b) {
                    best = Some(s);
                }
            }
        }
        best
    }

    #[test]
    fn matches_brute_force_on_a_large_scene() {
        let p = heavy_project(100_000);
        assert!(p.visible_triangles() >= 100_000);
        let mut rng = crate::testkit::Rng::new(5);
        let mut hits = 0;
        for _ in 0..40 {
            let origin = Vec3::new(rng.range(-9.0, 9.0), rng.range(2.0, 6.0), 9.0);
            let to = Vec3::new(rng.range(-4.0, 4.0), rng.range(0.0, 1.0), rng.range(-4.0, 4.0));
            let ray = Ray { origin, dir: (to - origin).normalize() };
            let (got, want) = (pick(&p, ray).map(|h| h.distance), slow_pick(&p, ray));
            match (got, want) {
                (Some(g), Some(w)) => assert!((g - w).abs() < 2e-3, "{g} {w}"),
                (g, w) => assert_eq!(g, w),
            }
            hits += usize::from(got.is_some());
        }
        assert!(hits > 20);
    }
}
