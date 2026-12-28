//! K Studios sculpt-mesh authoring: extract a real triangle mesh
//! from the smooth-union SDF sculpt (surface nets), with smooth
//! field-gradient normals and painted vertex colors. This is the
//! bridge from SDF authoring to a production mesh asset: the same
//! hero can be ray-marched for posters or exported as OBJ with
//! painted detail baked per-vertex for the mesh renderer / rig.
//! Original implementation, no external code.

use crate::math::Vec3;
use crate::sdf::{SdfPattern, SdfScene};
use std::collections::HashMap;

fn v(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }

#[derive(Clone, Debug, Default)]
pub struct SculptMesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Painted vertex colors (linear RGB), baked from the material
    /// plus hand-painted-style variation (see `painted_color`).
    pub colors: Vec<Vec3>,
    pub indices: Vec<[u32; 3]>,
}

#[derive(Clone, Copy, Debug)]
pub struct SculptMeshStats {
    pub vertices: usize,
    pub triangles: usize,
    pub degenerate: usize,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
    pub color_variance: f32,
}

impl SculptMesh {
    pub fn stats(&self) -> SculptMeshStats {
        let mut degenerate = 0usize;
        for t in &self.indices {
            let (a, b, c) = (self.positions[t[0] as usize],
                             self.positions[t[1] as usize],
                             self.positions[t[2] as usize]);
            if (b - a).cross(c - a).length() < 1e-9 { degenerate += 1; }
        }
        let mut lo = v(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut hi = v(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for p in &self.positions {
            lo = v(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = v(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        let mean = if self.colors.is_empty() { Vec3::ZERO } else {
            self.colors.iter().fold(Vec3::ZERO, |a, c| a + *c)
                * (1.0 / self.colors.len() as f32)
        };
        let var = if self.colors.is_empty() { 0.0 } else {
            self.colors.iter()
                .map(|c| (*c - mean).dot(*c - mean)).sum::<f32>()
                / self.colors.len() as f32
        };
        SculptMeshStats { vertices: self.positions.len(),
                          triangles: self.indices.len(), degenerate,
                          bounds_min: lo, bounds_max: hi,
                          color_variance: var }
    }

    pub fn validate(&self) -> Result<SculptMeshStats, String> {
        if self.positions.is_empty() || self.indices.is_empty() {
            return Err("sculpt mesh is empty".into());
        }
        if self.normals.len() != self.positions.len()
            || self.colors.len() != self.positions.len() {
            return Err("sculpt mesh attribute count mismatch".into());
        }
        for p in self.positions.iter().chain(&self.normals).chain(&self.colors) {
            if !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite() {
                return Err("sculpt mesh has non-finite attribute".into());
            }
        }
        let st = self.stats();
        if st.degenerate > st.triangles / 20 + 4 {
            return Err(format!("too many degenerate triangles: {}", st.degenerate));
        }
        Ok(st)
    }

    /// Wavefront OBJ with vertex colors (v x y z r g b) + normals.
    pub fn to_obj(&self, name: &str) -> String {
        let mut out = format!("# K Studios sculpt mesh: {name}\n# painted vertex colors\n");
        for (p, c) in self.positions.iter().zip(&self.colors) {
            // Store display-referred color so viewers show the paint.
            let enc = |x: f32| x.clamp(0.0, 1.0).powf(1.0 / 2.2);
            out.push_str(&format!("v {:.5} {:.5} {:.5} {:.4} {:.4} {:.4}\n",
                                  p.x, p.y, p.z, enc(c.x), enc(c.y), enc(c.z)));
        }
        for n in &self.normals {
            out.push_str(&format!("vn {:.5} {:.5} {:.5}\n", n.x, n.y, n.z));
        }
        for t in &self.indices {
            out.push_str(&format!("f {}//{} {}//{} {}//{}\n",
                                  t[0] + 1, t[0] + 1, t[1] + 1, t[1] + 1,
                                  t[2] + 1, t[2] + 1));
        }
        out
    }
}

fn hash3(p: Vec3) -> f32 {
    let n = (p.x * 127.1 + p.y * 311.7 + p.z * 74.7).sin() * 43758.5453;
    n - n.floor()
}
fn value_noise(p: Vec3) -> f32 {
    let i = v(p.x.floor(), p.y.floor(), p.z.floor());
    let f = v(p.x - i.x, p.y - i.y, p.z - i.z);
    let u = v(f.x * f.x * (3.0 - 2.0 * f.x), f.y * f.y * (3.0 - 2.0 * f.y),
              f.z * f.z * (3.0 - 2.0 * f.z));
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(l(hash3(i), hash3(i + v(1.0, 0.0, 0.0)), u.x),
        l(hash3(i + v(0.0, 1.0, 0.0)), hash3(i + v(1.0, 1.0, 0.0)), u.x), u.y),
      l(l(hash3(i + v(0.0, 0.0, 1.0)), hash3(i + v(1.0, 0.0, 1.0)), u.x),
        l(hash3(i + v(0.0, 1.0, 1.0)), hash3(i + v(1.0, 1.0, 1.0)), u.x), u.y),
      u.z)
}
/// Two-octave fbm: broad painted mottling + fine grain.
pub fn painted_fbm(p: Vec3) -> f32 {
    value_noise(p) * 0.65 + value_noise(p * 2.7 + v(13.1, 7.7, 3.3)) * 0.35
}

/// Painted color at a surface point: material albedo modulated by
/// hand-painted variation — broad tonal patches, fine grain and a
/// soft top-light paint gradient (lighter crowns, deeper undersides,
/// the way a texture artist paints form into the diffuse).
pub fn painted_color(scene: &SdfScene, p: Vec3, normal: Vec3) -> Vec3 {
    let m = scene.eval(p).material;
    if m.pattern == SdfPattern::StudioFloor || m.pattern == SdfPattern::StudioWall {
        return m.albedo;
    }
    let broad = painted_fbm(p * 2.2);
    let grain = value_noise(p * 34.0);
    let form = 0.88 + 0.24 * (normal.y * 0.5 + 0.5);
    let tint = (0.86 + broad * 0.28) * (0.95 + grain * 0.10) * form;
    // Slight warm/cool paint shift across patches, not just value.
    let warm = (broad - 0.5) * 0.10;
    v(m.albedo.x * tint * (1.0 + warm),
      m.albedo.y * tint,
      m.albedo.z * tint * (1.0 - warm))
}

/// Surface-nets extraction: one vertex per sign-changing cell at the
/// average of edge crossings, quads between neighbouring cells.
/// Smooth normals come from the field gradient, so the mesh shades
/// like the sculpt, not like facets.
pub fn extract_sculpt_mesh(scene: &SdfScene, min: Vec3, max: Vec3,
                           resolution: usize) -> SculptMesh {
    let res = resolution.max(4);
    let step = v((max.x - min.x) / res as f32,
                 (max.y - min.y) / res as f32,
                 (max.z - min.z) / res as f32);
    let n = res + 1;
    let mut field = vec![0.0f32; n * n * n];
    let idx = |x: usize, y: usize, z: usize| (z * n + y) * n + x;
    for z in 0..n { for y in 0..n { for x in 0..n {
        let p = v(min.x + step.x * x as f32, min.y + step.y * y as f32,
                  min.z + step.z * z as f32);
        field[idx(x, y, z)] = scene.distance(p);
    } } }
    // Vertex per cell that straddles the surface.
    let mut cell_vertex: HashMap<(usize, usize, usize), u32> = HashMap::new();
    let mut mesh = SculptMesh::default();
    const CORNERS: [(usize, usize, usize); 8] = [
        (0,0,0),(1,0,0),(0,1,0),(1,1,0),(0,0,1),(1,0,1),(0,1,1),(1,1,1)];
    const EDGES: [(usize, usize); 12] = [
        (0,1),(2,3),(4,5),(6,7),(0,2),(1,3),(4,6),(5,7),(0,4),(1,5),(2,6),(3,7)];
    for z in 0..res { for y in 0..res { for x in 0..res {
        let mut vals = [0.0f32; 8];
        let mut inside = 0;
        for (i, &(cx, cy, cz)) in CORNERS.iter().enumerate() {
            vals[i] = field[idx(x + cx, y + cy, z + cz)];
            if vals[i] < 0.0 { inside += 1; }
        }
        if inside == 0 || inside == 8 { continue; }
        let mut acc = Vec3::ZERO;
        let mut count = 0.0f32;
        for &(a, b) in &EDGES {
            if (vals[a] < 0.0) == (vals[b] < 0.0) { continue; }
            let t = vals[a] / (vals[a] - vals[b]);
            let pa = v(min.x + step.x * (x + CORNERS[a].0) as f32,
                       min.y + step.y * (y + CORNERS[a].1) as f32,
                       min.z + step.z * (z + CORNERS[a].2) as f32);
            let pb = v(min.x + step.x * (x + CORNERS[b].0) as f32,
                       min.y + step.y * (y + CORNERS[b].1) as f32,
                       min.z + step.z * (z + CORNERS[b].2) as f32);
            acc = acc + pa.lerp(pb, t.clamp(0.0, 1.0));
            count += 1.0;
        }
        if count == 0.0 { continue; }
        let p = acc * (1.0 / count);
        let normal = scene.normal(p);
        cell_vertex.insert((x, y, z), mesh.positions.len() as u32);
        mesh.positions.push(p);
        mesh.normals.push(normal);
        mesh.colors.push(painted_color(scene, p, normal));
    } } }
    // Quads across each sign-changing grid edge (3 axis directions).
    let quad = |mesh: &mut SculptMesh, cells: [(i32, i32, i32); 4], flip: bool| {
        let mut ids = [0u32; 4];
        for (i, &(cx, cy, cz)) in cells.iter().enumerate() {
            if cx < 0 || cy < 0 || cz < 0 { return; }
            match cell_vertex.get(&(cx as usize, cy as usize, cz as usize)) {
                Some(&id) => ids[i] = id,
                None => return,
            }
        }
        if flip { ids.swap(1, 3); }
        mesh.indices.push([ids[0], ids[1], ids[2]]);
        mesh.indices.push([ids[0], ids[2], ids[3]]);
    };
    for z in 0..n { for y in 0..n { for x in 0..n {
        let d = field[idx(x, y, z)];
        // X edge: cells around it in YZ.
        if x + 1 < n && (d < 0.0) != (field[idx(x + 1, y, z)] < 0.0) {
            let (x, y, z) = (x as i32, y as i32, z as i32);
            quad(&mut mesh, [(x, y - 1, z - 1), (x, y, z - 1),
                             (x, y, z), (x, y - 1, z)], d < 0.0);
        }
        if y + 1 < n && (d < 0.0) != (field[idx(x, y + 1, z)] < 0.0) {
            let (x, y, z) = (x as i32, y as i32, z as i32);
            quad(&mut mesh, [(x - 1, y, z - 1), (x - 1, y, z),
                             (x, y, z), (x, y, z - 1)], d < 0.0);
        }
        if z + 1 < n && (d < 0.0) != (field[idx(x, y, z + 1)] < 0.0) {
            let (x, y, z) = (x as i32, y as i32, z as i32);
            quad(&mut mesh, [(x - 1, y - 1, z), (x, y - 1, z),
                             (x, y, z), (x - 1, y, z)], d < 0.0);
        }
    } } }
    mesh
}

/// Extract the watermelon hero (solo scene, studio planes excluded
/// by bounding the volume above the floor and in front of the wall).
pub fn watermelon_sculpt_mesh(resolution: usize) -> SculptMesh {
    let scene = crate::sdf::watermelon_solo_sdf_scene();
    extract_sculpt_mesh(&scene, v(-1.85, 0.02, -1.15), v(1.85, 3.25, 1.25),
                        resolution)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sculpt_mesh_extracts_painted_hero() {
        let mesh = watermelon_sculpt_mesh(40);
        let st = mesh.validate().unwrap();
        assert!(st.vertices > 800, "vertices {}", st.vertices);
        assert!(st.triangles > 1200, "triangles {}", st.triangles);
        // Hero-sized bounds, standing on the floor.
        assert!(st.bounds_max.y > 2.6 && st.bounds_min.y < 0.25);
        assert!(st.bounds_max.x - st.bounds_min.x > 2.2);
        // Painted detail: vertex colors actually vary.
        assert!(st.color_variance > 0.002, "variance {}", st.color_variance);
        // Normals are unit length.
        for n in mesh.normals.iter().take(50) {
            assert!((n.length() - 1.0).abs() < 0.05, "normal {n:?}");
        }
        let obj = mesh.to_obj("watermelon");
        assert!(obj.contains("\nv ") && obj.contains("\nf "));
    }

    #[test]
    fn painted_detail_varies_smoothly() {
        // Neighbouring points paint similarly (no speckle noise),
        // distant points differ (broad mottling exists).
        let a = painted_fbm(v(0.0, 1.9, 0.6));
        let b = painted_fbm(v(0.03, 1.9, 0.6));
        let c = painted_fbm(v(1.4, 2.6, 0.2));
        assert!((a - b).abs() < 0.08, "a {a} b {b}");
        assert!((a - c).abs() > 0.01, "a {a} c {c}");
    }
}
