//! Carved holes as real geometry.
//!
//! `killer-render` paints a [`Carve`] per pixel. Here the surface is cut along
//! the rim of the carve and the piece inside is pushed onto its far wall, so
//! every renderer, shadow and exported model has the hole.

use crate::math::Vec3;
use crate::scene::{Carve, CarveShape, Mesh, Node};
use std::collections::HashMap;

/// Height of the flat top of a [`CarveShape::DSmile`], in radii.
const FLAT_TOP: f32 = 0.32;
/// Longest edge near a carve, in its smallest radius.
const FINE: f32 = 0.22;
/// Passes of halving edges. Each doubles the resolution.
const PASSES: usize = 7;
const MOST_TRIANGLES: usize = 400_000;

/// Cuts all carves of a tree into its meshes. Walls of holes become children
/// named `"<part> cavity 1"` and so on. Skinned parts keep their carves: new
/// points would have no bones.
pub fn cut_carves(node: &mut Node) {
    node.children.iter_mut().for_each(cut_carves);
    if node.skin.is_some() || node.carves.is_empty() {
        return;
    }
    let (Some(mesh), Some(material)) = (&mut node.mesh, node.material) else { return };
    // Like the renderer: what is see-through has no holes.
    if material.alpha < 0.99 {
        return;
    }
    for (i, c) in std::mem::take(&mut node.carves).iter().enumerate() {
        let Some(wall) = cut(mesh, c) else { continue };
        let mut inside = material;
        inside.color = c.interior.unwrap_or_else(|| material.color.scaled(0.32));
        inside.pattern = crate::scene::PATTERN_NONE;
        inside.trim = crate::scene::TRIM_NONE;
        (inside.wear, inside.metallic, inside.clearcoat) = (0.0, 0.0, 0.0);
        (inside.roughness, inside.normal_strength, inside.variation) = (0.85, 0.0, 0.0);
        (inside.sheen, inside.fold_shade, inside.curl_shade) = (0.0, 0.0, 0.0);
        let mut hole = Node::new(&format!("{} cavity {}", node.name, i + 1));
        hole.mesh = Some(wall);
        hole.material = Some(inside);
        node.children.push(hole);
    }
}

/// Removes the part of `mesh` inside the carve and returns the wall of the hole.
pub fn cut(mesh: &mut Mesh, c: &Carve) -> Option<Mesh> {
    c.validate().ok()?;
    refine(mesh, c);
    let value: Vec<f32> = mesh.positions.iter().map(|p| level(c, *p)).collect();
    if !value.iter().any(|v| *v < 0.0) {
        return None;
    }
    let mut kept = Vec::with_capacity(mesh.indices.len());
    let mut taken = Vec::new();
    let mut rim: HashMap<(u32, u32), u32> = HashMap::new();
    for t in std::mem::take(&mut mesh.indices) {
        let within = t.map(|i| value[i as usize] < 0.0);
        match within.iter().filter(|w| **w).count() {
            0 => kept.push(t),
            3 => taken.push(t),
            n => {
                // Turn the triangle so that the single corner comes first.
                let single = within.iter().position(|w| *w == (n == 1)).unwrap();
                let [a, b, d] = [t[single], t[(single + 1) % 3], t[(single + 2) % 3]];
                let (ab, ad) = (crossing(mesh, &mut rim, c, a, b), crossing(mesh, &mut rim, c, a, d));
                let (one, two) = ([a, ab, ad], [[ab, b, d], [ab, d, ad]]);
                if n == 1 {
                    taken.push(one);
                    kept.extend(two);
                } else {
                    kept.push(one);
                    taken.extend(two);
                }
            }
        }
    }
    mesh.indices = kept;
    Some(wall(mesh, &taken, c))
}

/// Below zero inside the carve. In radii, so only the sign and the zero count.
fn level(c: &Carve, p: Vec3) -> f32 {
    let u = own(c, p - c.center);
    match c.shape {
        CarveShape::Ellipsoid => u.length() - 1.0,
        CarveShape::DSmile => (u.length() - 1.0).max(u.y - FLAT_TOP),
        CarveShape::Box => u.x.abs().max(u.y.abs()).max(u.z.abs()) - 1.0,
    }
}

fn own(c: &Carve, v: Vec3) -> Vec3 {
    Vec3::new(v.x / c.radii.x, v.y / c.radii.y, v.z / c.radii.z)
}

/// Halves long edges near the carve. An edge is judged by its ends only, so
/// both of its triangles agree and no cracks appear, even along seams.
fn refine(mesh: &mut Mesh, c: &Carve) {
    let longest = c.radii.x.min(c.radii.y).min(c.radii.z) * FINE;
    for _ in 0..PASSES {
        if mesh.indices.len() > MOST_TRIANGLES {
            return;
        }
        let mut middles: HashMap<(u32, u32), Option<u32>> = HashMap::new();
        let mut out = Vec::with_capacity(mesh.indices.len());
        let mut split = false;
        for t in std::mem::take(&mut mesh.indices) {
            let mut middle = |mesh: &mut Mesh, i: u32, j: u32| {
                *middles.entry((i.min(j), i.max(j))).or_insert_with(|| {
                    let (a, b) = (mesh.positions[i as usize], mesh.positions[j as usize]);
                    let length = (b - a).length();
                    let m = (a + b) * 0.5 - c.center;
                    let reach = length;
                    let near = m.x.abs() < c.radii.x + reach && m.y.abs() < c.radii.y + reach && m.z.abs() < c.radii.z + reach;
                    (length > longest && near).then(|| between(mesh, i, j, 0.5))
                })
            };
            let m = [middle(mesh, t[0], t[1]), middle(mesh, t[1], t[2]), middle(mesh, t[2], t[0])];
            split |= m.iter().any(Option::is_some);
            match m {
                [None, None, None] => out.push(t),
                [Some(x), Some(y), Some(z)] => {
                    out.extend([[t[0], x, z], [x, t[1], y], [z, y, t[2]], [x, y, z]]);
                }
                _ => {
                    // Turn it so that the first edge is split and the last is not.
                    let k = (0..3).find(|k| m[*k].is_some() && m[(k + 2) % 3].is_none()).unwrap();
                    let (a, b, d) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    let x = m[k].unwrap();
                    match m[(k + 1) % 3] {
                        None => out.extend([[a, x, d], [x, b, d]]),
                        Some(y) => out.extend([[a, x, d], [x, y, d], [x, b, y]]),
                    }
                }
            }
        }
        mesh.indices = out;
        if !split {
            return;
        }
    }
}

/// New point on the edge from `i` to `j`. The order of the two does not matter.
fn between(mesh: &mut Mesh, i: u32, j: u32, t: f32) -> u32 {
    let (a, b) = (i as usize, j as usize);
    let (ua, ub) = (mesh.uv(a), mesh.uv(b));
    mesh.positions.push(mesh.positions[a].lerp(mesh.positions[b], t));
    if !mesh.normals.is_empty() {
        let n = mesh.normals[a].lerp(mesh.normals[b], t);
        mesh.normals.push(if n.length() > 1e-6 { n.normalize() } else { mesh.normals[a] });
    }
    if !mesh.uvs.is_empty() {
        mesh.uvs.push([ua[0] + (ub[0] - ua[0]) * t, ua[1] + (ub[1] - ua[1]) * t]);
    }
    mesh.positions.len() as u32 - 1
}

/// Where the edge meets the carve; once per edge.
fn crossing(mesh: &mut Mesh, rim: &mut HashMap<(u32, u32), u32>, c: &Carve, i: u32, j: u32) -> u32 {
    let key = (i.min(j), i.max(j));
    if let Some(k) = rim.get(&key) {
        return *k;
    }
    let (a, b) = (mesh.positions[key.0 as usize], mesh.positions[key.1 as usize]);
    let first = level(c, a) < 0.0;
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        if (level(c, a.lerp(b, mid)) < 0.0) == first { lo = mid } else { hi = mid }
    }
    let k = between(mesh, key.0, key.1, (lo + hi) * 0.5);
    rim.insert(key, k);
    k
}

/// The piece that was cut out, pushed in onto the far side of the carve.
fn wall(mesh: &Mesh, taken: &[[u32; 3]], c: &Carve) -> Mesh {
    let mut out = Mesh::default();
    let mut at: HashMap<u32, u32> = HashMap::new();
    for t in taken {
        out.indices.push(t.map(|i| {
            *at.entry(i).or_insert_with(|| {
                out.positions.push(mesh.positions[i as usize]);
                out.uvs.push(mesh.uv(i as usize));
                out.positions.len() as u32 - 1
            })
        }));
    }
    let area = |t: &[u32; 3]| {
        let [a, b, d] = t.map(|i| out.positions[i as usize]);
        (b - a).cross(d - a)
    };
    let outward = out.indices.iter().map(area).fold(Vec3::ZERO, |s, n| s + n);
    if outward.length() > 1e-12 {
        let inward = outward.normalize() * -1.0;
        for p in &mut out.positions {
            // Points of the rim stay, which closes the hole.
            if level(c, *p) < -1e-4 {
                *p = *p + inward * way_out(c, *p, inward);
            }
        }
    }
    out.normals = vec![inward_or_up(outward); out.positions.len()];
    out.recompute_smooth_normals();
    out
}

fn inward_or_up(n: Vec3) -> Vec3 {
    if n.length() > 1e-12 { n.normalize() } else { Vec3::Y }
}

/// Distance from a point inside the carve to its surface.
fn way_out(c: &Carve, p: Vec3, dir: Vec3) -> f32 {
    let (u, d) = (own(c, p - c.center), own(c, dir));
    let ball = || {
        let (a, b, k) = (d.dot(d), u.dot(d), u.dot(u) - 1.0);
        (-b + (b * b - a * k).max(0.0).sqrt()) / a.max(1e-12)
    };
    let side = |u: f32, d: f32| if d.abs() < 1e-9 { f32::INFINITY } else { (d.signum() - u) / d };
    match c.shape {
        CarveShape::Ellipsoid => ball(),
        CarveShape::DSmile if d.y > 1e-9 => ball().min((FLAT_TOP - u.y) / d.y),
        CarveShape::DSmile => ball(),
        CarveShape::Box => side(u.x, d.x).min(side(u.y, d.y)).min(side(u.z, d.z)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Color, Material};

    fn carve(shape: CarveShape) -> Carve {
        Carve { shape, center: Vec3::new(0.0, -0.1, 0.9), radii: Vec3::new(0.35, 0.2, 0.3), softness: 0.3, interior: None }
    }

    /// Edges by the places of their ends: how often each is used.
    fn open_edges(parts: &[&Mesh]) -> usize {
        let key = |p: Vec3| [p.x, p.y, p.z].map(|v| (v * 20_000.0).round() as i64);
        let mut count: HashMap<_, i32> = HashMap::new();
        for m in parts {
            for t in &m.indices {
                let k = t.map(|i| key(m.positions[i as usize]));
                if k[0] == k[1] || k[1] == k[2] || k[2] == k[0] { continue; }
                for (a, b) in [(k[0], k[1]), (k[1], k[2]), (k[2], k[0])] {
                    *count.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
                }
            }
        }
        count.values().filter(|n| **n != 0).count()
    }

    #[test]
    fn a_hole_is_open_has_a_wall_and_leaves_no_crack() {
        for shape in [CarveShape::Ellipsoid, CarveShape::DSmile, CarveShape::Box] {
            let c = carve(shape);
            let mut m = Mesh::sphere(1.0, 24, 16);
            assert_eq!(open_edges(&[&m]), 0, "the sphere itself");
            let wall = cut(&mut m, &c).unwrap();
            assert!(m.positions.len() == m.normals.len() && m.positions.len() == m.uvs.len());
            // Nothing of the surface is left in the hole.
            for t in &m.indices {
                let [a, b, d] = t.map(|i| m.positions[i as usize]);
                assert!(level(&c, (a + b + d) * (1.0 / 3.0)) > -0.02, "{shape:?}");
            }
            assert_eq!(open_edges(&[&m, &wall]), 0, "{shape:?}: a crack at the rim");
            let deepest = wall.positions.iter().map(|p| p.length()).fold(1.0, f32::min);
            assert!(deepest < 0.75, "{shape:?}: {deepest}");
            // The wall is seen from the front.
            let front: f32 = wall.normals.iter().map(|n| n.z).sum::<f32>() / wall.normals.len() as f32;
            assert!(front > 0.3, "{shape:?}: {front}");
            assert!(wall.positions.iter().chain(&wall.normals).all(|p| p.length().is_finite()));
        }
    }

    #[test]
    fn a_carve_that_misses_changes_nothing_to_see() {
        let mut m = Mesh::sphere(1.0, 24, 16);
        let far = Carve { center: Vec3::new(0.0, 0.0, 5.0), ..carve(CarveShape::Ellipsoid) };
        assert!(cut(&mut m, &far).is_none());
        assert_eq!(m.indices.len(), Mesh::sphere(1.0, 24, 16).indices.len());
    }

    #[test]
    fn walls_are_children_with_the_colour_inside() {
        let mut n = Node::new("Body");
        n.mesh = Some(Mesh::sphere(1.0, 24, 16));
        n.material = Some(Material::matte(Color::rgb(1.0, 0.5, 0.25)));
        let red = Color::rgb(0.4, 0.0, 0.0);
        n.carves = vec![
            Carve { interior: Some(red), ..carve(CarveShape::DSmile) },
            Carve { center: Vec3::new(0.3, 0.4, 0.8), radii: Vec3::new(0.12, 0.12, 0.1), ..carve(CarveShape::Ellipsoid) },
        ];
        cut_carves(&mut n);
        assert!(n.carves.is_empty());
        let names: Vec<_> = n.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Body cavity 1", "Body cavity 2"]);
        assert_eq!(n.children[0].material.unwrap().color, red);
        assert!((n.children[1].material.unwrap().color.r - 0.32).abs() < 1e-6);
    }
}
