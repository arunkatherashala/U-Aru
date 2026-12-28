//! K Studios cinematic pipeline step (original Fruit Wars only):
//! ECS debris/particles (SoA), Voronoi fracture, pose-space
//! corrective blendshapes, SSS + SSR + BVH path-trace approximation,
//! voxel volumetrics and deep compositing — integrated on the
//! Benchmark02 scene for motion validation.
//!
//! Honest scope: deterministic CPU approximations. No GPU, no FEM
//! flesh, no true volumetrics in the rasterizer yet; the voxel
//! raymarcher and deep compositor are validated numerically and
//! drive the alpha puffs/debris seen in the motion frames.

use std::collections::HashMap;
use crate::math::{Quat, Vec3};
use crate::scene::{Color, Material, Mesh, Node, QualityProfile, Scene};

#[derive(Clone, Debug)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self { Self(seed.max(1)) }
    pub fn next_f32(&mut self) -> f32 {
        let mut x = self.0; x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        self.0 = x; ((x >> 40) as f32) / ((1u64 << 24) as f32)
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 { lo + self.next_f32() * (hi - lo) }
    pub fn dir(&mut self) -> Vec3 {
        loop {
            let p = Vec3::new(self.range(-1., 1.), self.range(-1., 1.), self.range(-1., 1.));
            let l2 = p.dot(p);
            if (0.01..=1.0).contains(&l2) { return p.normalize(); }
        }
    }
}

// ================= ECS debris + particles (SoA) =================
pub const KIND_DEBRIS: u8 = 0;
pub const KIND_SPARK: u8 = 1;
pub const KIND_DUST: u8 = 2;

/// Structure-of-arrays entity store: one column per component, so a
/// system touches contiguous memory (the ECS lesson from Sai's
/// Marvel-pipeline notes) instead of chasing per-object pointers.
#[derive(Clone, Debug, Default)]
pub struct DebrisWorld {
    pub pos: Vec<Vec3>, pub vel: Vec<Vec3>,
    pub rot: Vec<Quat>, pub angvel: Vec<Vec3>,
    pub scale: Vec<f32>, pub kind: Vec<u8>,
    pub life: Vec<f32>, pub alive: Vec<bool>,
    pub gravity: f32, pub ground_y: f32,
}
impl DebrisWorld {
    pub fn new() -> Self { Self { gravity: -5.5, ground_y: 0.04, ..Default::default() } }
    pub fn len(&self) -> usize { self.pos.len() }
    pub fn is_empty(&self) -> bool { self.pos.is_empty() }
    pub fn alive_count(&self) -> usize { self.alive.iter().filter(|&&a| a).count() }
    pub fn spawn(&mut self, p: Vec3, v: Vec3, scale: f32, kind: u8, life: f32, rng: &mut Rng) {
        self.pos.push(p); self.vel.push(v);
        self.rot.push(Quat::from_euler(rng.range(0., 3.), rng.range(0., 3.), rng.range(0., 3.)));
        self.angvel.push(Vec3::new(rng.range(-4., 4.), rng.range(-4., 4.), rng.range(-4., 4.)));
        self.scale.push(scale); self.kind.push(kind);
        self.life.push(life); self.alive.push(true);
    }
    /// Explosion burst: debris chunks + sparks + dust in one ECS.
    pub fn spawn_burst(&mut self, origin: Vec3, count: usize, seed: u64, power: f32) {
        let mut rng = Rng::new(seed);
        for i in 0..count {
            let kind = match i % 5 { 0 | 1 => KIND_DEBRIS, 2 | 3 => KIND_SPARK, _ => KIND_DUST };
            let d = rng.dir();
            let up = Vec3::new(d.x, d.y.abs() * 0.9 + 0.35, d.z).normalize();
            let speed = power * match kind { KIND_DEBRIS => rng.range(0.5, 1.4),
                KIND_SPARK => rng.range(1.2, 2.6), _ => rng.range(0.25, 0.7) };
            let scale = match kind { KIND_DEBRIS => rng.range(0.03, 0.11),
                KIND_SPARK => rng.range(0.012, 0.03), _ => rng.range(0.06, 0.16) };
            let life = match kind { KIND_DUST => rng.range(2.5, 4.5), _ => rng.range(3.0, 6.0) };
            self.spawn(origin + d * 0.15, up * speed, scale, kind, life, &mut rng);
        }
    }
    /// One fixed step: integrate, drag, ground bounce, spatial-hash
    /// debris/debris separation, lifetime. Deterministic.
    pub fn step(&mut self, dt: f32) {
        let n = self.len();
        for i in 0..n {
            if !self.alive[i] { continue; }
            self.life[i] -= dt;
            if self.life[i] <= 0.0 { self.alive[i] = false; continue; }
            let g = match self.kind[i] { KIND_DUST => self.gravity * 0.06,
                KIND_SPARK => self.gravity * 0.55, _ => self.gravity };
            let drag = match self.kind[i] { KIND_DUST => 0.55, KIND_SPARK => 0.25, _ => 0.04 };
            self.vel[i] = self.vel[i] + Vec3::new(0.0, g, 0.0) * dt;
            self.vel[i] = self.vel[i] * (1.0 - drag * dt).max(0.0);
            if self.kind[i] == KIND_DUST { // buoyant drift
                self.vel[i].x += (self.pos[i].y * 2.1).sin() * 0.12 * dt;
            }
            self.pos[i] = self.pos[i] + self.vel[i] * dt;
            let r = self.scale[i];
            if self.pos[i].y < self.ground_y + r && self.kind[i] != KIND_DUST {
                self.pos[i].y = self.ground_y + r;
                if self.vel[i].y < 0.0 { self.vel[i].y = -self.vel[i].y * 0.38; }
                self.vel[i].x *= 0.72; self.vel[i].z *= 0.72;
                self.angvel[i] = self.angvel[i] * 0.6;
            }
            let w = self.angvel[i];
            if w.length() > 1e-5 {
                let dq = Quat::from_axis_angle(w.normalize(), w.length() * dt);
                self.rot[i] = (dq * self.rot[i]).normalize();
            }
        }
        // Spatial hash collisions (debris only; sparks/dust pass).
        let cell = 0.30f32;
        let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
        for i in 0..n {
            if self.alive[i] && self.kind[i] == KIND_DEBRIS {
                let p = self.pos[i];
                grid.entry(((p.x / cell) as i32, (p.y / cell) as i32, (p.z / cell) as i32))
                    .or_default().push(i);
            }
        }
        let mut pushes: Vec<(usize, Vec3)> = Vec::new();
        for bucket in grid.values() {
            for (a, &i) in bucket.iter().enumerate() {
                for &j in &bucket[a + 1..] {
                    let d = self.pos[j] - self.pos[i];
                    let min_d = self.scale[i] + self.scale[j];
                    let l = d.length();
                    if l > 1e-6 && l < min_d {
                        let push = d.normalize() * ((min_d - l) * 0.5);
                        pushes.push((i, push * -1.0)); pushes.push((j, push));
                    }
                }
            }
        }
        for (i, p) in pushes { self.pos[i] = self.pos[i] + p; }
    }
    pub fn simulate(&mut self, seconds: f32, dt: f32) {
        let steps = (seconds / dt).ceil() as usize;
        for _ in 0..steps { self.step(dt); }
    }
    pub fn all_finite(&self) -> bool {
        self.pos.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite())
    }
    pub fn kinetic_energy(&self) -> f32 {
        (0..self.len()).filter(|&i| self.alive[i])
            .map(|i| 0.5 * self.scale[i] * self.vel[i].dot(self.vel[i])).sum()
    }
    /// Merged render node for one kind (instancing substitute until
    /// GPU instanced draw lands): rotated boxes in one mesh.
    pub fn to_node(&self, name: &str, kind: u8, material: Material, max_render: usize) -> Node {
        let mut mesh = Mesh::default();
        let mut drawn = 0usize;
        for i in 0..self.len() {
            if drawn >= max_render { break; }
            if !self.alive[i] || self.kind[i] != kind { continue; }
            append_box(&mut mesh, self.pos[i], self.rot[i], self.scale[i] * 2.0);
            drawn += 1;
        }
        Node::new(name).with_mesh(mesh, material)
    }
}

fn append_box(mesh: &mut Mesh, center: Vec3, rot: Quat, size: f32) {
    let h = size * 0.5;
    let faces: [(Vec3, [Vec3; 4]); 6] = [
        (Vec3::new(0., 0., 1.), [Vec3::new(-h, -h, h), Vec3::new(h, -h, h), Vec3::new(h, h, h), Vec3::new(-h, h, h)]),
        (Vec3::new(0., 0., -1.), [Vec3::new(h, -h, -h), Vec3::new(-h, -h, -h), Vec3::new(-h, h, -h), Vec3::new(h, h, -h)]),
        (Vec3::new(1., 0., 0.), [Vec3::new(h, -h, h), Vec3::new(h, -h, -h), Vec3::new(h, h, -h), Vec3::new(h, h, h)]),
        (Vec3::new(-1., 0., 0.), [Vec3::new(-h, -h, -h), Vec3::new(-h, -h, h), Vec3::new(-h, h, h), Vec3::new(-h, h, -h)]),
        (Vec3::Y, [Vec3::new(-h, h, h), Vec3::new(h, h, h), Vec3::new(h, h, -h), Vec3::new(-h, h, -h)]),
        (Vec3::new(0., -1., 0.), [Vec3::new(-h, -h, -h), Vec3::new(h, -h, -h), Vec3::new(h, -h, h), Vec3::new(-h, -h, h)]),
    ];
    for (normal, corners) in faces {
        let base = mesh.positions.len() as u32;
        for (c, uv) in corners.iter().zip([[0., 0.], [1., 0.], [1., 1.], [0., 1.]]) {
            mesh.positions.push(center + rot.rotate(*c));
            mesh.normals.push(rot.rotate(normal));
            mesh.uvs.push(uv);
        }
        mesh.indices.push([base, base + 1, base + 2]);
        mesh.indices.push([base, base + 2, base + 3]);
    }
}

// ================= Voronoi fracture =================
#[derive(Clone, Debug)]
pub struct FractureChunk {
    pub seed: Vec3, pub centroid: Vec3, pub volume: f32,
    pub mesh: Mesh, // local coords around centroid
}

/// Clip a convex polyhedron (polygon faces) by half-space n·x <= d,
/// adding the cap face. Returns None if clipped away entirely.
fn clip_polyhedron(faces: &[Vec<Vec3>], n: Vec3, d: f32) -> Option<Vec<Vec<Vec3>>> {
    let mut out: Vec<Vec<Vec3>> = Vec::new();
    let mut cap: Vec<Vec3> = Vec::new();
    for face in faces {
        let mut poly: Vec<Vec3> = Vec::new();
        let m = face.len();
        for i in 0..m {
            let (a, b) = (face[i], face[(i + 1) % m]);
            let (da, db) = (n.dot(a) - d, n.dot(b) - d);
            if da <= 1e-7 { poly.push(a); }
            if (da < 0.0) != (db < 0.0) && (da - db).abs() > 1e-9 {
                let p = a.lerp(b, da / (da - db));
                poly.push(p); cap.push(p);
            }
        }
        // Dedupe consecutive points (degenerate slivers hurt volume).
        poly.dedup_by(|a, b| (*a - *b).length() < 1e-7);
        if poly.len() >= 3 { out.push(poly); }
    }
    if out.is_empty() { return None; }
    // Cap face from intersection points, sorted around centroid.
    cap.dedup_by(|a, b| (*a - *b).length() < 1e-6);
    let mut uniq: Vec<Vec3> = Vec::new();
    for p in cap { if !uniq.iter().any(|q| (*q - p).length() < 1e-6) { uniq.push(p); } }
    if uniq.len() >= 3 {
        let c = uniq.iter().fold(Vec3::ZERO, |s, p| s + *p) * (1.0 / uniq.len() as f32);
        let helper = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::new(1., 0., 0.) };
        let u = n.cross(helper).normalize();
        let v = n.cross(u).normalize();
        uniq.sort_by(|a, b| {
            let (pa, pb) = (*a - c, *b - c);
            pa.dot(v).atan2(pa.dot(u)).partial_cmp(&pb.dot(v).atan2(pb.dot(u)))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        // Ensure cap normal points along +n (outward).
        let e1 = uniq[1] - uniq[0]; let e2 = uniq[2] - uniq[0];
        if e1.cross(e2).dot(n) < 0.0 { uniq.reverse(); }
        out.push(uniq);
    }
    Some(out)
}

fn polyhedron_volume_centroid(faces: &[Vec<Vec3>]) -> (f32, Vec3) {
    let (mut vol, mut cen) = (0f32, Vec3::ZERO);
    for face in faces {
        for i in 1..face.len().saturating_sub(1) {
            let (a, b, c) = (face[0], face[i], face[i + 1]);
            let v = a.dot(b.cross(c)) / 6.0;
            vol += v; cen = cen + (a + b + c) * (v * 0.25);
        }
    }
    if vol.abs() > 1e-9 { (vol, cen * (1.0 / vol)) } else { (vol, Vec3::ZERO) }
}

/// Voronoi-fracture an axis-aligned box: each seed's cell is the box
/// clipped by every bisector half-space (exact convex cells, volume
/// conserved — validated in tests/report).
pub fn fracture_box(center: Vec3, size: Vec3, seeds: &[Vec3]) -> Vec<FractureChunk> {
    let h = size * 0.5;
    let corner = |sx: f32, sy: f32, sz: f32| center + Vec3::new(sx * h.x, sy * h.y, sz * h.z);
    let box_faces: Vec<Vec<Vec3>> = vec![
        vec![corner(-1., -1., 1.), corner(1., -1., 1.), corner(1., 1., 1.), corner(-1., 1., 1.)],
        vec![corner(1., -1., -1.), corner(-1., -1., -1.), corner(-1., 1., -1.), corner(1., 1., -1.)],
        vec![corner(1., -1., 1.), corner(1., -1., -1.), corner(1., 1., -1.), corner(1., 1., 1.)],
        vec![corner(-1., -1., -1.), corner(-1., -1., 1.), corner(-1., 1., 1.), corner(-1., 1., -1.)],
        vec![corner(-1., 1., 1.), corner(1., 1., 1.), corner(1., 1., -1.), corner(-1., 1., -1.)],
        vec![corner(-1., -1., -1.), corner(1., -1., -1.), corner(1., -1., 1.), corner(-1., -1., 1.)],
    ];
    let mut chunks = Vec::new();
    for (i, &seed) in seeds.iter().enumerate() {
        let mut faces = box_faces.clone();
        for (j, &other) in seeds.iter().enumerate() {
            if i == j { continue; }
            let n = other - seed;
            if n.length() < 1e-6 { continue; }
            let d = n.dot((seed + other) * 0.5);
            match clip_polyhedron(&faces, n, d) {
                Some(f) => faces = f,
                None => { faces = Vec::new(); break; }
            }
        }
        if faces.is_empty() { continue; }
        let (volume, centroid) = polyhedron_volume_centroid(&faces);
        if volume <= 1e-7 { continue; }
        let mut mesh = Mesh::default();
        for face in &faces {
            let normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize();
            let base = mesh.positions.len() as u32;
            for p in face {
                mesh.positions.push(*p - centroid);
                mesh.normals.push(normal);
                mesh.uvs.push([(p.x - center.x) / size.x + 0.5, (p.y - center.y) / size.y + 0.5]);
            }
            for k in 1..face.len() - 1 {
                mesh.indices.push([base, base + k as u32, base + k as u32 + 1]);
            }
        }
        chunks.push(FractureChunk { seed, centroid, volume, mesh });
    }
    chunks
}

/// Jittered-grid seeds inside a box (avoids sliver cells).
pub fn fracture_seeds(center: Vec3, size: Vec3, grid: (usize, usize, usize), seed: u64) -> Vec<Vec3> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::new();
    for ix in 0..grid.0 { for iy in 0..grid.1 { for iz in 0..grid.2 {
        let f = |i: usize, n: usize| (i as f32 + 0.5) / n as f32 - 0.5;
        let jitter = Vec3::new(rng.range(-0.3, 0.3) / grid.0 as f32,
            rng.range(-0.3, 0.3) / grid.1 as f32, rng.range(-0.3, 0.3) / grid.2 as f32);
        out.push(center + Vec3::new(
            (f(ix, grid.0) + jitter.x) * size.x,
            (f(iy, grid.1) + jitter.y) * size.y,
            (f(iz, grid.2) + jitter.z) * size.z));
    } } }
    out
}

// ================= Corrective blendshapes (pose-space) =================
/// Pose-space deformation: sculpted corrective deltas at sample
/// poses, RBF-interpolated at runtime (the corrective-blendshape
/// lesson — joints keep volume instead of collapsing).
#[derive(Clone, Debug)]
pub struct PoseCorrector {
    pub samples: Vec<(Vec<f32>, Vec<Vec3>)>,
    pub radius: f32,
}
impl PoseCorrector {
    pub fn new(radius: f32) -> Self { Self { samples: Vec::new(), radius: radius.max(1e-4) } }
    pub fn add_sample(&mut self, pose: Vec<f32>, deltas: Vec<Vec3>) {
        self.samples.push((pose, deltas));
    }
    pub fn evaluate(&self, pose: &[f32]) -> Vec<Vec3> {
        let n = self.samples.first().map(|s| s.1.len()).unwrap_or(0);
        let mut out = vec![Vec3::ZERO; n];
        let mut wsum = 0f32;
        for (sample_pose, deltas) in &self.samples {
            let d2: f32 = pose.iter().zip(sample_pose).map(|(a, b)| (a - b).powi(2)).sum();
            let w = (-d2 / (self.radius * self.radius)).exp();
            wsum += w;
            for (o, d) in out.iter_mut().zip(deltas) { *o = *o + *d * w; }
        }
        if wsum > 1e-9 { for o in &mut out { *o = *o * (1.0 / wsum); } }
        out
    }
    pub fn apply(&self, mesh: &mut Mesh, pose: &[f32]) -> f32 {
        let deltas = self.evaluate(pose);
        let mut max_d = 0f32;
        for (p, d) in mesh.positions.iter_mut().zip(&deltas) {
            *p = *p + *d; max_d = max_d.max(d.length());
        }
        mesh.recompute_smooth_normals();
        max_d
    }
}

/// Muscle-bulge corrective for a flexing joint: radial push away
/// from the bone axis, gaussian falloff along it.
pub fn flex_corrective_deltas(verts: &[Vec3], joint: Vec3, axis: Vec3,
        radius: f32, bulge: f32) -> Vec<Vec3> {
    let axis = axis.normalize();
    verts.iter().map(|v| {
        let rel = *v - joint;
        let along = axis.dot(rel);
        let radial = rel - axis * along;
        let fall = (-(along / radius).powi(2)).exp();
        if radial.length() < 1e-6 { Vec3::ZERO }
        else { radial.normalize() * (bulge * fall) }
    }).collect()
}

// ================= SSS / SSR / path-trace approx =================
/// Dipole-style transmittance through a slab (ears/nose/fruit skin
/// backlight): exp(-sigma * thickness), tinted per channel.
pub fn sss_transmittance(thickness: f32, sigma: Color) -> Color {
    Color::rgb((-sigma.r * thickness).exp(), (-sigma.g * thickness).exp(),
        (-sigma.b * thickness).exp())
}
/// Wrap-diffuse + backlight SSS shading approximation.
pub fn sss_shade(normal: Vec3, light_dir: Vec3, view_dir: Vec3,
        albedo: Color, sss_color: Color, thickness: f32, strength: f32) -> Color {
    let ndl = normal.dot(light_dir);
    let wrap = ((ndl + 0.5) / 1.5).clamp(0.0, 1.0).powf(1.5);
    let back = view_dir.dot(light_dir * -1.0).max(0.0).powf(3.0)
        * (1.0 - ndl.max(0.0));
    let t = sss_transmittance(thickness, Color::rgb(1.2, 2.2, 3.2));
    Color::rgb(
        albedo.r * wrap + sss_color.r * t.r * back * strength,
        albedo.g * wrap + sss_color.g * t.g * back * strength,
        albedo.b * wrap + sss_color.b * t.b * back * strength)
}

/// Screen-space reflection march over a depth buffer. Returns the
/// hit pixel + confidence (edge fade); None when the ray leaves the
/// screen or passes in front of all geometry (SSR's known limit).
pub fn ssr_march(depth: &[f32], width: usize, height: usize,
        start: [f32; 2], dir: [f32; 2], start_depth: f32,
        depth_slope: f32, steps: usize) -> Option<(usize, usize, f32)> {
    let mut prev_diff = f32::INFINITY;
    for s in 1..=steps {
        let t = s as f32;
        let x = start[0] + dir[0] * t;
        let y = start[1] + dir[1] * t;
        if x < 0.0 || y < 0.0 || x >= width as f32 || y >= height as f32 { return None; }
        let ray_depth = start_depth + depth_slope * t;
        let buf = depth[y as usize * width + x as usize];
        let diff = ray_depth - buf;
        if diff >= 0.0 && prev_diff < 0.0 && diff < 1.5 {
            let edge = (x.min(width as f32 - x) / width as f32)
                .min(y.min(height as f32 - y) / height as f32) * 4.0;
            return Some((x as usize, y as usize, edge.clamp(0.0, 1.0)));
        }
        prev_diff = diff;
    }
    None
}

/// Triangle BVH (median split) for path-trace shadow/GI rays.
#[derive(Clone, Debug)]
pub struct BvhTri { pub a: Vec3, pub b: Vec3, pub c: Vec3, pub albedo: Color }
#[derive(Clone, Debug)]
struct BvhNode { lo: Vec3, hi: Vec3, left: Option<usize>, right: Option<usize>,
    tris: Vec<usize> }
#[derive(Clone, Debug)]
pub struct TriBvh { pub tris: Vec<BvhTri>, nodes: Vec<BvhNode> }
impl TriBvh {
    pub fn build(tris: Vec<BvhTri>) -> Self {
        let mut bvh = Self { tris, nodes: Vec::new() };
        if !bvh.tris.is_empty() {
            let idx: Vec<usize> = (0..bvh.tris.len()).collect();
            bvh.build_node(idx);
        }
        bvh
    }
    fn build_node(&mut self, mut idx: Vec<usize>) -> usize {
        let (mut lo, mut hi) = (Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
            Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY));
        for &i in &idx {
            for p in [self.tris[i].a, self.tris[i].b, self.tris[i].c] {
                lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
                hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
            }
        }
        let id = self.nodes.len();
        self.nodes.push(BvhNode { lo, hi, left: None, right: None, tris: Vec::new() });
        if idx.len() <= 4 {
            self.nodes[id].tris = idx;
            return id;
        }
        let ext = hi - lo;
        let axis = if ext.x >= ext.y && ext.x >= ext.z { 0 }
            else if ext.y >= ext.z { 1 } else { 2 };
        let coord = |p: Vec3| [p.x, p.y, p.z][axis];
        idx.sort_by(|&a, &b| {
            let ca = coord((self.tris[a].a + self.tris[a].b + self.tris[a].c) * (1.0 / 3.0));
            let cb = coord((self.tris[b].a + self.tris[b].b + self.tris[b].c) * (1.0 / 3.0));
            ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal)
        });
        let mid = idx.len() / 2;
        let right_idx = idx.split_off(mid);
        let left = self.build_node(idx);
        let right = self.build_node(right_idx);
        self.nodes[id].left = Some(left);
        self.nodes[id].right = Some(right);
        id
    }
    pub fn ray_hit(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<(f32, Vec3, Color)> {
        if self.nodes.is_empty() { return None; }
        let mut best: Option<(f32, Vec3, Color)> = None;
        let mut stack = vec![0usize];
        while let Some(id) = stack.pop() {
            let node = &self.nodes[id];
            if !ray_aabb(origin, dir, node.lo, node.hi, best.map(|b| b.0).unwrap_or(max_t)) {
                continue;
            }
            for &ti in &node.tris {
                let tri = &self.tris[ti];
                if let Some(t) = ray_triangle(origin, dir, tri) {
                    if t > 1e-4 && t < best.map(|b| b.0).unwrap_or(max_t) {
                        let n = (tri.b - tri.a).cross(tri.c - tri.a).normalize();
                        best = Some((t, n, tri.albedo));
                    }
                }
            }
            if let Some(l) = node.left { stack.push(l); }
            if let Some(r) = node.right { stack.push(r); }
        }
        best
    }
}
fn ray_aabb(o: Vec3, d: Vec3, lo: Vec3, hi: Vec3, max_t: f32) -> bool {
    let (mut tmin, mut tmax) = (0f32, max_t);
    for (oc, dc, lc, hc) in [(o.x, d.x, lo.x, hi.x), (o.y, d.y, lo.y, hi.y), (o.z, d.z, lo.z, hi.z)] {
        if dc.abs() < 1e-9 {
            if oc < lc || oc > hc { return false; }
        } else {
            let inv = 1.0 / dc;
            let (mut t0, mut t1) = ((lc - oc) * inv, (hc - oc) * inv);
            if t0 > t1 { std::mem::swap(&mut t0, &mut t1); }
            tmin = tmin.max(t0); tmax = tmax.min(t1);
            if tmax < tmin { return false; }
        }
    }
    true
}
fn ray_triangle(o: Vec3, d: Vec3, tri: &BvhTri) -> Option<f32> {
    let e1 = tri.b - tri.a; let e2 = tri.c - tri.a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 { return None; }
    let inv = 1.0 / det;
    let tv = o - tri.a;
    let u = tv.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) { return None; }
    let q = tv.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 { return None; }
    let t = e2.dot(q) * inv;
    if t > 1e-4 { Some(t) } else { None }
}

/// One-bounce path-trace approximation: direct light with BVH
/// shadow ray + cosine hemisphere GI bounce. Returns (radiance,
/// sample variance) so noise is measured, not hidden.
pub fn path_trace_point(bvh: &TriBvh, point: Vec3, normal: Vec3, albedo: Color,
        light_dir: Vec3, light_color: Color, samples: usize, seed: u64) -> (Color, f32) {
    let ndl = normal.dot(light_dir).max(0.0);
    let shadowed = bvh.ray_hit(point + normal * 0.01, light_dir, 50.0).is_some();
    let direct = if shadowed { 0.0 } else { ndl };
    let mut rng = Rng::new(seed);
    let helper = if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::new(1., 0., 0.) };
    let tangent = normal.cross(helper).normalize();
    let bitangent = normal.cross(tangent).normalize();
    let (mut gi, mut gi_sq) = (Vec3::ZERO, 0f32);
    for _ in 0..samples.max(1) {
        // Cosine-weighted hemisphere direction.
        let (r1, r2) = (rng.next_f32(), rng.next_f32());
        let phi = r1 * std::f32::consts::TAU;
        let (sin_t, cos_t) = (r2.sqrt(), (1.0 - r2).sqrt());
        let dir = (tangent * (phi.cos() * sin_t) + bitangent * (phi.sin() * sin_t)
            + normal * cos_t).normalize();
        let bounce = match bvh.ray_hit(point + normal * 0.01, dir, 50.0) {
            Some((_, hn, alb)) => {
                let l = hn.dot(light_dir).max(0.0);
                Vec3::new(alb.r, alb.g, alb.b) * l
            }
            None => Vec3::new(0.25, 0.30, 0.40), // sky
        };
        gi = gi + bounce;
        gi_sq += bounce.dot(bounce);
    }
    let n = samples.max(1) as f32;
    gi = gi * (1.0 / n);
    let variance = (gi_sq / n - gi.dot(gi)).max(0.0);
    let radiance = Color::rgb(
        albedo.r * (light_color.r * direct + gi.x * 0.6),
        albedo.g * (light_color.g * direct + gi.y * 0.6),
        albedo.b * (light_color.b * direct + gi.z * 0.6));
    (radiance, variance)
}

// ================= Volumetrics + deep compositing =================
#[derive(Clone, Debug)]
pub struct VoxelGrid {
    pub dims: (usize, usize, usize), pub min: Vec3, pub cell: f32,
    pub density: Vec<f32>,
}
impl VoxelGrid {
    pub fn new(dims: (usize, usize, usize), min: Vec3, cell: f32) -> Self {
        Self { dims, min, cell, density: vec![0.0; dims.0 * dims.1 * dims.2] }
    }
    fn idx(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.dims.1 + y) * self.dims.0 + x
    }
    pub fn inject_sphere(&mut self, center: Vec3, radius: f32, amount: f32) {
        for z in 0..self.dims.2 { for y in 0..self.dims.1 { for x in 0..self.dims.0 {
            let p = self.min + Vec3::new((x as f32 + 0.5) * self.cell,
                (y as f32 + 0.5) * self.cell, (z as f32 + 0.5) * self.cell);
            let d = (p - center).length() / radius;
            if d < 1.0 {
                let i = self.idx(x, y, z);
                self.density[i] += amount * (1.0 - d * d);
            }
        } } }
    }
    pub fn sample(&self, p: Vec3) -> f32 {
        let local = (p - self.min) * (1.0 / self.cell) - Vec3::new(0.5, 0.5, 0.5);
        let (x0, y0, z0) = (local.x.floor(), local.y.floor(), local.z.floor());
        let (fx, fy, fz) = (local.x - x0, local.y - y0, local.z - z0);
        let get = |x: i32, y: i32, z: i32| -> f32 {
            if x < 0 || y < 0 || z < 0 || x >= self.dims.0 as i32
                || y >= self.dims.1 as i32 || z >= self.dims.2 as i32 { 0.0 }
            else { self.density[self.idx(x as usize, y as usize, z as usize)] }
        };
        let (x0, y0, z0) = (x0 as i32, y0 as i32, z0 as i32);
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        lerp(
            lerp(lerp(get(x0, y0, z0), get(x0 + 1, y0, z0), fx),
                 lerp(get(x0, y0 + 1, z0), get(x0 + 1, y0 + 1, z0), fx), fy),
            lerp(lerp(get(x0, y0, z0 + 1), get(x0 + 1, y0, z0 + 1), fx),
                 lerp(get(x0, y0 + 1, z0 + 1), get(x0 + 1, y0 + 1, z0 + 1), fx), fy),
            fz)
    }
    /// Raymarch: extinction + single-scatter in-lighting with
    /// Henyey-Greenstein phase. Returns (scattered, transmittance).
    pub fn raymarch(&self, origin: Vec3, dir: Vec3, max_dist: f32,
            steps: usize, light_dir: Vec3, albedo: Color) -> (Color, f32) {
        let step = max_dist / steps.max(1) as f32;
        let cos_theta = dir.dot(light_dir * -1.0).clamp(-1.0, 1.0);
        let g = 0.35f32;
        let phase = (1.0 - g * g) / (4.0 * std::f32::consts::PI
            * (1.0 + g * g - 2.0 * g * cos_theta).powf(1.5));
        let (mut transmittance, mut scattered) = (1f32, Color::rgb(0., 0., 0.));
        for s in 0..steps {
            let p = origin + dir * ((s as f32 + 0.5) * step);
            let d = self.sample(p);
            if d <= 1e-5 { continue; }
            let absorb = (-d * step).exp();
            let add = transmittance * (1.0 - absorb) * phase * 6.0;
            scattered = Color::rgb(scattered.r + albedo.r * add,
                scattered.g + albedo.g * add, scattered.b + albedo.b * add);
            transmittance *= absorb;
            if transmittance < 0.01 { break; }
        }
        (scattered, transmittance)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DeepSample { pub depth: f32, pub color: Color, pub alpha: f32 }
/// Deep composite: sort front-to-back, accumulate premultiplied —
/// a character walking through smoke is correctly half-hidden.
pub fn deep_composite(samples: &[DeepSample]) -> [f32; 4] {
    let mut sorted: Vec<DeepSample> = samples.to_vec();
    sorted.sort_by(|a, b| a.depth.partial_cmp(&b.depth)
        .unwrap_or(std::cmp::Ordering::Equal));
    let (mut rgb, mut alpha) = (Color::rgb(0., 0., 0.), 0f32);
    for s in sorted {
        let a = s.alpha.clamp(0.0, 1.0) * (1.0 - alpha);
        rgb = Color::rgb(rgb.r + s.color.r * a, rgb.g + s.color.g * a, rgb.b + s.color.b * a);
        alpha += a;
        if alpha >= 0.999 { break; }
    }
    [rgb.r, rgb.g, rgb.b, alpha]
}
pub fn deep_merge(a: &[DeepSample], b: &[DeepSample]) -> Vec<DeepSample> {
    let mut out = a.to_vec(); out.extend_from_slice(b);
    out.sort_by(|x, y| x.depth.partial_cmp(&y.depth)
        .unwrap_or(std::cmp::Ordering::Equal));
    out
}

// ================= Integrated validation + scene =================
#[derive(Clone, Debug)]
pub struct CinematicReport {
    pub ecs_entities: usize, pub ecs_alive: usize, pub ecs_step_ms: f32,
    pub chunks: usize, pub chunk_volume_ratio: f32,
    pub corrector_max_delta: f32, pub sss_backlight_r: f32,
    pub ssr_hit: bool, pub pt_radiance: f32, pub pt_variance: f32,
    pub volumetric_transmittance: f32, pub deep_alpha: f32,
}
impl CinematicReport {
    pub fn passed(&self) -> bool {
        self.ecs_entities >= 4000 && self.ecs_alive > 0
            && self.chunks >= 20 && (self.chunk_volume_ratio - 1.0).abs() < 0.02
            && self.corrector_max_delta > 0.01 && self.sss_backlight_r > 0.0
            && self.ssr_hit && self.pt_radiance > 0.0
            && self.volumetric_transmittance < 0.95 && self.deep_alpha > 0.5
    }
    pub fn to_markdown(&self) -> String {
        format!("# K Studios — Cinematic Pipeline Validation\n\n\
            Original Fruit Wars only. CPU approximations, measured:\n\n\
            | System | Result |\n|---|---|\n\
            | ECS debris+particles (SoA) | {} entities, {} alive, {:.2} ms/step |\n\
            | Voronoi fracture | {} chunks, volume ratio {:.4} (1.0 = conserved) |\n\
            | Corrective blendshape (RBF pose-space) | max delta {:.3} |\n\
            | SSS backlight (red channel) | {:.3} |\n\
            | SSR march hit | {} |\n\
            | BVH path-trace approx | radiance {:.3}, variance {:.4} |\n\
            | Voxel volumetric raymarch | transmittance {:.3} |\n\
            | Deep composite alpha | {:.3} |\n\
            | **Gate** | **{}** |\n",
            self.ecs_entities, self.ecs_alive, self.ecs_step_ms,
            self.chunks, self.chunk_volume_ratio, self.corrector_max_delta,
            self.sss_backlight_r, self.ssr_hit, self.pt_radiance,
            self.pt_variance, self.volumetric_transmittance, self.deep_alpha,
            if self.passed() { "PASS" } else { "FAIL" })
    }
}

pub fn cinematic_report() -> CinematicReport {
    // ECS: 4000 entities, timed steps.
    let mut world = DebrisWorld::new();
    world.spawn_burst(Vec3::new(0., 1.5, 0.), 4000, 42, 2.2);
    let start = std::time::Instant::now();
    world.simulate(2.0, 1.0 / 60.0);
    let ecs_step_ms = start.elapsed().as_secs_f32() * 1000.0 / 120.0;
    // Voronoi fracture volume conservation.
    let center = Vec3::new(0., 1.2, 0.);
    let size = Vec3::new(0.8, 2.4, 0.8);
    let seeds = fracture_seeds(center, size, (3, 4, 2), 7);
    let chunks = fracture_box(center, size, &seeds);
    let vol: f32 = chunks.iter().map(|c| c.volume).sum();
    // Corrective blendshape on a capsule "arm".
    let arm = Mesh::capsule(0.16, 0.7, 12);
    let mut corrector = PoseCorrector::new(0.6);
    corrector.add_sample(vec![0.0], vec![Vec3::ZERO; arm.positions.len()]);
    corrector.add_sample(vec![1.0], flex_corrective_deltas(
        &arm.positions, Vec3::ZERO, Vec3::Y, 0.45, 0.12));
    let deltas = corrector.evaluate(&[0.85]);
    let corrector_max_delta = deltas.iter().map(|d| d.length()).fold(0f32, f32::max);
    // SSS backlight (light behind, viewer in front).
    let sss = sss_shade(Vec3::new(0., 0., 1.), Vec3::new(0.2, 0.3, -1.).normalize(),
        Vec3::new(0., 0., 1.), Color::rgb(0.8, 0.15, 0.12),
        Color::rgb(1.0, 0.35, 0.25), 0.6, 1.2);
    // SSR over a synthetic depth buffer (floor plane receding).
    let (w, h) = (64usize, 64usize);
    let mut depth = vec![20f32; w * h];
    for y in 32..h { for x in 0..w { depth[y * w + x] = 4.0 + (h - y) as f32 * 0.05; } }
    let ssr = ssr_march(&depth, w, h, [32., 20.], [0., 1.], 5.5, 0.02, 40);
    // BVH path-trace approx: ground + colored wall.
    let mut tris = Vec::new();
    let quad = |tris: &mut Vec<BvhTri>, a: Vec3, b: Vec3, c: Vec3, d: Vec3, alb: Color| {
        tris.push(BvhTri { a, b, c, albedo: alb });
        tris.push(BvhTri { a, b: c, c: d, albedo: alb });
    };
    quad(&mut tris, Vec3::new(-5., 0., -5.), Vec3::new(5., 0., -5.),
        Vec3::new(5., 0., 5.), Vec3::new(-5., 0., 5.), Color::rgb(0.5, 0.5, 0.55));
    quad(&mut tris, Vec3::new(-5., 0., -3.), Vec3::new(5., 0., -3.),
        Vec3::new(5., 4., -3.), Vec3::new(-5., 4., -3.), Color::rgb(0.7, 0.3, 0.2));
    let bvh = TriBvh::build(tris);
    let (rad, var) = path_trace_point(&bvh, Vec3::new(0., 0.01, 0.), Vec3::Y,
        Color::rgb(0.8, 0.8, 0.8), Vec3::new(-0.4, 1., 0.3).normalize(),
        Color::rgb(1., 0.96, 0.88), 64, 99);
    // Voxel volumetrics.
    let mut grid = VoxelGrid::new((24, 24, 24), Vec3::new(-3., 0., -3.), 0.25);
    grid.inject_sphere(Vec3::new(0., 1.5, 0.), 1.4, 1.6);
    let (_, transmittance) = grid.raymarch(Vec3::new(0., 1.5, 6.),
        Vec3::new(0., 0., -1.), 12.0, 64, Vec3::new(-0.4, 1., 0.3).normalize(),
        Color::rgb(0.9, 0.85, 0.8));
    // Deep composite: smoke in front of hero.
    let deep = deep_composite(&[
        DeepSample { depth: 6.0, color: Color::rgb(0.8, 0.1, 0.1), alpha: 1.0 },
        DeepSample { depth: 4.0, color: Color::rgb(0.7, 0.7, 0.75), alpha: 0.45 },
        DeepSample { depth: 5.0, color: Color::rgb(0.6, 0.6, 0.65), alpha: 0.35 },
    ]);
    CinematicReport {
        ecs_entities: world.len(), ecs_alive: world.alive_count(), ecs_step_ms,
        chunks: chunks.len(),
        chunk_volume_ratio: vol / (size.x * size.y * size.z),
        corrector_max_delta, sss_backlight_r: sss.r,
        ssr_hit: ssr.is_some(),
        pt_radiance: (rad.r + rad.g + rad.b) / 3.0, pt_variance: var,
        volumetric_transmittance: transmittance, deep_alpha: deep[3],
    }
}

/// Motion scene at t in 0..1: Benchmark02 CINEMATIC base + fractured
/// pillar exploding (Voronoi chunks), ECS debris/sparks/dust burst,
/// volumetric alpha puffs (density from the voxel grid), reflective
/// arena disc (SSR/PT-approx surface). Original characters only.
pub fn build_cinematic_scene(t: f32) -> Result<Scene, String> {
    let (mut scene, report) = crate::benchmark::build_benchmark02(QualityProfile::Cinematic)?;
    let wide = report.shots[0].1;
    scene.camera = wide;
    scene.camera.position = Vec3::new(wide.position.x - 1.1 * t,
        wide.position.y - 0.2 * t, wide.position.z - 1.4 * t);
    scene.camera.set_lens(24.0 + 5.0 * t);
    let ease = 1.0 - (1.0 - t).powi(3);
    // Fractured pillar right of DarkKing, chunks fly apart with t.
    let pillar_center = Vec3::new(5.0, 1.5, 1.1);
    let pillar_size = Vec3::new(0.85, 3.0, 0.85);
    let seeds = fracture_seeds(pillar_center, pillar_size, (3, 5, 2), 11);
    let chunks = fracture_box(pillar_center, pillar_size, &seeds);
    let mut stone = Material::preset("stone", Color::rgb(0.52, 0.54, 0.58));
    stone.pattern = crate::scene::PATTERN_STONE_BLOCKS;
    let mut rng = Rng::new(5);
    for (i, chunk) in chunks.into_iter().enumerate() {
        let dir = (chunk.centroid - pillar_center + Vec3::new(0., 0.4, 0.)).normalize();
        let dist = ease * (0.4 + (i % 7) as f32 * 0.22);
        let pos = chunk.centroid + dir * dist
            + Vec3::new(0., ease * 0.5 - ease * ease * 0.9, 0.);
        let rot = Quat::from_euler(rng.range(-1., 1.) * ease * 2.2,
            rng.range(-1., 1.) * ease * 2.2, rng.range(-1., 1.) * ease * 2.2);
        let node = Node::new(&format!("FractureChunk_{i}"))
            .with_mesh(chunk.mesh, stone).at(pos).rotated(rot);
        scene.root.children.push(node);
    }
    // ECS burst at pillar base, simulated to t.
    let mut world = DebrisWorld::new();
    world.ground_y = 0.05;
    world.spawn_burst(Vec3::new(5.0, 1.2, 1.1), 1600, 42, 1.7);
    world.simulate(0.15 + t * 2.0, 1.0 / 60.0);
    let mut debris_mat = Material::preset("stone", Color::rgb(0.45, 0.46, 0.50));
    debris_mat.pattern = crate::scene::PATTERN_STONE_BLOCKS;
    scene.root.children.push(world.to_node("EcsDebris", KIND_DEBRIS, debris_mat, 420));
    let mut spark_mat = Material::glowing(Color::rgb(1.0, 0.62, 0.18),
        Color::rgb(1.0, 0.45, 0.10));
    spark_mat.alpha = 0.85;
    scene.root.children.push(world.to_node("EcsSparks", KIND_SPARK, spark_mat, 420));
    // Volumetric puffs: voxel density drives alpha + scale growth.
    let mut grid = VoxelGrid::new((24, 24, 24), Vec3::new(2.0, 0., -1.9), 0.25);
    grid.inject_sphere(Vec3::new(5.0, 1.4, 1.1), 1.5, 1.8);
    let mut puff_rng = Rng::new(23);
    for i in 0..16 {
        let p = Vec3::new(5.0 + puff_rng.range(-1.1, 1.1) * (0.4 + ease),
            0.7 + puff_rng.range(0., 2.0) * (0.5 + ease * 0.7),
            1.1 + puff_rng.range(-0.8, 0.8));
        let density = grid.sample(p);
        let mut mat = Material::matte(Color::rgb(0.62, 0.63, 0.68));
        mat.alpha = (1.0 - (-density * (0.22 + ease * 0.35)).exp()).clamp(0.04, 0.38);
        mat.roughness = 1.0;
        let r = 0.35 + ease * 0.55 + puff_rng.range(0., 0.25);
        let node = Node::new(&format!("VolumePuff_{i}"))
            .with_mesh(Mesh::sphere(r, 14, 10), mat).at(p);
        scene.root.children.push(node);
    }
    // Reflective arena disc (SSR/PT surface stand-in, env reflection).
    let mut mirror = Material::pbr(Color::rgb(0.35, 0.38, 0.45), 0.12, 0.9, 0.9, 0.0, 0.6);
    mirror.alpha = 0.32;
    let disc = Node::new("ReflectiveArenaDisc")
        .with_mesh(Mesh::disc(2.7, 40), mirror)
        .at(Vec3::new(0.4, 0.06, 0.6));
    scene.root.children.push(disc);
    Ok(scene)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecs_burst_simulates_and_stays_finite() {
        let mut w = DebrisWorld::new();
        w.spawn_burst(Vec3::new(0., 1.5, 0.), 2000, 42, 2.2);
        assert_eq!(w.len(), 2000);
        let e0 = w.kinetic_energy();
        w.simulate(1.5, 1.0 / 60.0);
        assert!(w.all_finite());
        assert!(w.alive_count() > 1000);
        assert!(w.kinetic_energy() < e0, "energy should dissipate");
        assert!(w.pos.iter().all(|p| p.y > -0.5), "nothing falls through floor");
    }

    #[test]
    fn voronoi_fracture_conserves_volume() {
        let center = Vec3::new(0., 1.2, 0.);
        let size = Vec3::new(0.8, 2.4, 0.8);
        let seeds = fracture_seeds(center, size, (3, 4, 2), 7);
        let chunks = fracture_box(center, size, &seeds);
        assert!(chunks.len() >= 20, "chunks {}", chunks.len());
        let vol: f32 = chunks.iter().map(|c| c.volume).sum();
        let ratio = vol / (size.x * size.y * size.z);
        assert!((ratio - 1.0).abs() < 0.02, "volume ratio {ratio}");
        assert!(chunks.iter().all(|c| c.volume > 0.0 && !c.mesh.indices.is_empty()));
    }

    #[test]
    fn corrective_blendshape_interpolates_pose_space() {
        let arm = Mesh::capsule(0.16, 0.7, 12);
        let mut c = PoseCorrector::new(0.6);
        c.add_sample(vec![0.0], vec![Vec3::ZERO; arm.positions.len()]);
        c.add_sample(vec![1.0], flex_corrective_deltas(
            &arm.positions, Vec3::ZERO, Vec3::Y, 0.45, 0.12));
        let rest = c.evaluate(&[0.0]).iter().map(|d| d.length()).fold(0f32, f32::max);
        let flex = c.evaluate(&[1.0]).iter().map(|d| d.length()).fold(0f32, f32::max);
        let mid = c.evaluate(&[0.5]).iter().map(|d| d.length()).fold(0f32, f32::max);
        assert!(flex > 0.03, "flex bulge {flex}");
        assert!(rest < flex * 0.2, "rest {rest} vs flex {flex}");
        assert!(mid > rest && mid < flex, "mid {mid}");
    }

    #[test]
    fn sss_ssr_pathtrace_volumetric_deep() {
        // SSS: thin slab transmits red more than blue.
        let t = sss_transmittance(0.6, Color::rgb(1.2, 2.2, 3.2));
        assert!(t.r > t.g && t.g > t.b && t.r > 0.3);
        // SSR hits the floor plane, misses off-screen.
        let (w, h) = (64usize, 64usize);
        let mut depth = vec![20f32; w * h];
        for y in 32..h { for x in 0..w { depth[y * w + x] = 4.0 + (h - y) as f32 * 0.05; } }
        assert!(ssr_march(&depth, w, h, [32., 20.], [0., 1.], 5.5, 0.02, 40).is_some());
        assert!(ssr_march(&depth, w, h, [32., 20.], [0., -1.], 5.5, 0.02, 40).is_none());
        // BVH shadow: wall blocks, open sky does not.
        let wall = TriBvh::build(vec![
            BvhTri { a: Vec3::new(-2., 0., -3.), b: Vec3::new(2., 0., -3.),
                c: Vec3::new(2., 3., -3.), albedo: Color::rgb(0.7, 0.3, 0.2) },
            BvhTri { a: Vec3::new(-2., 0., -3.), b: Vec3::new(2., 3., -3.),
                c: Vec3::new(-2., 3., -3.), albedo: Color::rgb(0.7, 0.3, 0.2) },
        ]);
        assert!(wall.ray_hit(Vec3::new(0., 1., 0.), Vec3::new(0., 0., -1.), 50.).is_some());
        assert!(wall.ray_hit(Vec3::new(0., 1., 0.), Vec3::new(0., 1., 0.), 50.).is_none());
        // Volumetric: dense puff attenuates, empty grid does not.
        let mut grid = VoxelGrid::new((16, 16, 16), Vec3::new(-2., 0., -2.), 0.25);
        grid.inject_sphere(Vec3::new(0., 1.5, 0.), 1.2, 2.0);
        let (_, tr) = grid.raymarch(Vec3::new(0., 1.5, 5.), Vec3::new(0., 0., -1.),
            10., 48, Vec3::Y, Color::rgb(0.9, 0.9, 0.9));
        assert!(tr < 0.9, "transmittance {tr}");
        let empty = VoxelGrid::new((4, 4, 4), Vec3::ZERO, 0.25);
        let (_, tr2) = empty.raymarch(Vec3::new(0., 1., 5.), Vec3::new(0., 0., -1.),
            10., 16, Vec3::Y, Color::rgb(1., 1., 1.));
        assert!((tr2 - 1.0).abs() < 1e-6);
        // Deep: smoke half-hides hero, order-independent.
        let a = deep_composite(&[
            DeepSample { depth: 6., color: Color::rgb(1., 0., 0.), alpha: 1. },
            DeepSample { depth: 4., color: Color::rgb(0.7, 0.7, 0.7), alpha: 0.5 }]);
        let b = deep_composite(&[
            DeepSample { depth: 4., color: Color::rgb(0.7, 0.7, 0.7), alpha: 0.5 },
            DeepSample { depth: 6., color: Color::rgb(1., 0., 0.), alpha: 1. }]);
        assert!((a[0] - b[0]).abs() < 1e-6 && a[3] > 0.99);
        assert!(a[0] > 0.5 && a[0] < 1.0, "hero dimmed by smoke: {}", a[0]);
    }

    #[test]
    fn cinematic_report_gate() {
        let r = cinematic_report();
        assert!(r.passed(), "{}", r.to_markdown());
    }
}
