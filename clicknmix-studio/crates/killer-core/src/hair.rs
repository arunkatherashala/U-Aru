//! K Studios Cloth/Hair engine, phase 1 (missing-6 build).
//!
//! Cloth already exists (`physics::Cloth`, verlet cape). This adds
//! Hair: groomed strands on a scalp sphere, verlet chain simulation
//! with gravity, wind, stiffness and sphere collision (head), and
//! a renderable ribbon/tube node. Deterministic fixed-step.

use crate::math::Vec3;
use crate::scene::{Color, Material, Mesh, Node};

#[derive(Clone, Debug)]
pub struct HairStrand {
    pub points: Vec<Vec3>,
    prev: Vec<Vec3>,
    pub root: Vec3,
    pub segment: f32,
}
impl HairStrand {
    pub fn new(root: Vec3, direction: Vec3, length: f32, segments: usize) -> Self {
        let segments = segments.max(2);
        let segment = length / segments as f32;
        let dir = direction.normalize();
        let points: Vec<Vec3> = (0..=segments)
            .map(|i| root + dir * (segment * i as f32)).collect();
        Self { prev: points.clone(), points, root, segment }
    }
    pub fn tip(&self) -> Vec3 { *self.points.last().unwrap() }
    /// Verlet step: gravity + wind, root pinned, length constraints,
    /// pushed out of the head sphere.
    pub fn step(&mut self, dt: f32, gravity: Vec3, wind: Vec3,
                head_center: Vec3, head_radius: f32) {
        let dt = dt.clamp(0.0001, 0.05);
        for i in 1..self.points.len() {
            let p = self.points[i];
            let velocity = (p - self.prev[i]) * 0.96; // damping
            self.prev[i] = p;
            self.points[i] = p + velocity + (gravity + wind) * (dt * dt);
        }
        self.points[0] = self.root;
        for _ in 0..3 {
            self.points[0] = self.root;
            for i in 1..self.points.len() {
                let delta = self.points[i] - self.points[i - 1];
                let dist = delta.length().max(1e-6);
                let diff = (dist - self.segment) / dist;
                if i == 1 {
                    self.points[i] = self.points[i] - delta * diff;
                } else {
                    self.points[i] = self.points[i] - delta * (diff * 0.5);
                    self.points[i - 1] = self.points[i - 1] + delta * (diff * 0.5);
                }
            }
            // Head collision: keep hair outside the scalp sphere.
            for i in 1..self.points.len() {
                let from_head = self.points[i] - head_center;
                let d = from_head.length();
                if d < head_radius && d > 1e-6 {
                    self.points[i] = head_center + from_head * (head_radius / d);
                }
            }
        }
    }
    pub fn max_stretch(&self) -> f32 {
        self.points.windows(2)
            .map(|w| (w[1] - w[0]).length() / self.segment)
            .fold(0.0, f32::max)
    }
}

#[derive(Clone, Debug)]
pub struct HairSystem {
    pub strands: Vec<HairStrand>,
    pub head_center: Vec3,
    pub head_radius: f32,
    pub wind: Vec3,
    pub time: f32,
}
impl HairSystem {
    /// Groom: strands distributed over the top of the scalp sphere
    /// (golden-spiral), flowing down/outward. Deterministic.
    pub fn groom(head_center: Vec3, head_radius: f32, count: usize,
                 length: f32, segments: usize) -> HairSystem {
        let mut strands = Vec::new();
        let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
        for i in 0..count {
            // y from 1.0 (top) down to 0.15 (sides), never face front low.
            let f = if count > 1 { i as f32 / (count - 1) as f32 } else { 0.0 };
            let y = 1.0 - f * 0.85;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let theta = golden * i as f32;
            let normal = Vec3::new(r * theta.cos(), y, r * theta.sin());
            let root = head_center + normal * head_radius;
            let flow = (normal + Vec3::new(0.0, -0.8, 0.0)).normalize();
            strands.push(HairStrand::new(root, flow, length, segments));
        }
        HairSystem { strands, head_center, head_radius,
                     wind: Vec3::ZERO, time: 0.0 }
    }
    pub fn simulate(&mut self, seconds: f32) {
        let steps = ((seconds / (1.0 / 60.0)).ceil() as usize).max(1);
        for _ in 0..steps {
            self.time += 1.0 / 60.0;
            // Gusting wind like the cloth cape.
            let gust = 0.6 + 0.4 * (self.time * 2.1).sin();
            let wind = self.wind * gust;
            for strand in &mut self.strands {
                strand.step(1.0 / 60.0, Vec3::new(0.0, -9.8, 0.0), wind,
                            self.head_center, self.head_radius * 1.02);
            }
        }
    }
    /// Camera-facing tapered ribbon node (phase 2): each strand
    /// segment is a quad whose side vector faces the camera, width
    /// tapering root -> tip, UV v running along the strand, and
    /// both windings emitted so backface culling never eats hair.
    pub fn to_ribbon_node(&self, name: &str, color: Color,
                          camera_pos: Vec3, root_width: f32,
                          tip_width: f32) -> Node {
        let mut mesh = Mesh::default();
        for strand in &self.strands {
            let segs = strand.points.len() - 1;
            for (i, w) in strand.points.windows(2).enumerate() {
                let dir = (w[1] - w[0]).normalize();
                let mid = (w[0] + w[1]) * 0.5;
                let view = (camera_pos - mid).normalize();
                let side_raw = dir.cross(view);
                let side_dir = if side_raw.length() < 0.05 {
                    dir.cross(Vec3::Y).normalize()
                } else { side_raw.normalize() };
                let t0 = i as f32 / segs as f32;
                let t1 = (i + 1) as f32 / segs as f32;
                let w0 = (root_width + (tip_width - root_width) * t0) * 0.5;
                let w1 = (root_width + (tip_width - root_width) * t1) * 0.5;
                let base = mesh.positions.len() as u32;
                let pts = [w[0] - side_dir * w0, w[0] + side_dir * w0,
                           w[1] + side_dir * w1, w[1] - side_dir * w1];
                let uvs = [[0.0, t0], [1.0, t0], [1.0, t1], [0.0, t1]];
                for (p, uv) in pts.iter().zip(uvs) {
                    mesh.positions.push(*p);
                    mesh.normals.push(view);
                    mesh.uvs.push(uv);
                }
                mesh.indices.push([base, base + 1, base + 2]);
                mesh.indices.push([base, base + 2, base + 3]);
                mesh.indices.push([base, base + 2, base + 1]);
                mesh.indices.push([base, base + 3, base + 2]);
            }
        }
        let mut mat = Material::preset("cloth", color);
        mat.alpha = 0.85; // VQ3.9: softens strand cage over face
        Node::new(name).with_mesh(mesh, mat)
    }

    /// True tube node (phase 2): `sides`-gon tube per strand with
    /// parallel-transport frames (no twisting along the strand),
    /// radius tapering to the tip. For hero close-ups.
    pub fn to_tube_node(&self, name: &str, color: Color,
                        sides: usize, root_radius: f32) -> Node {
        let sides = sides.clamp(3, 12);
        let mut mesh = Mesh::default();
        for strand in &self.strands {
            let segs = strand.points.len() - 1;
            // Initial frame perpendicular to first segment.
            let first_dir = (strand.points[1] - strand.points[0]).normalize();
            let mut normal = first_dir.cross(Vec3::Y);
            if normal.length() < 0.05 { normal = first_dir.cross(Vec3::new(1.0,0.0,0.0)); }
            normal = normal.normalize();
            let mut ring_bases = Vec::new();
            for (i, p) in strand.points.iter().enumerate() {
                let dir = if i < segs {
                    (strand.points[i + 1] - *p).normalize()
                } else {
                    (*p - strand.points[i - 1]).normalize()
                };
                // Parallel transport: project previous normal.
                normal = (normal - dir * normal.dot(dir)).normalize();
                if normal.length() < 0.05 {
                    normal = dir.cross(Vec3::Y).normalize();
                }
                let binormal = dir.cross(normal).normalize();
                let t = i as f32 / segs as f32;
                let radius = root_radius * (1.0 - 0.75 * t);
                ring_bases.push(mesh.positions.len() as u32);
                for s in 0..sides {
                    let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                    let offset = normal * a.cos() + binormal * a.sin();
                    mesh.positions.push(*p + offset * radius);
                    mesh.normals.push(offset);
                    mesh.uvs.push([s as f32 / sides as f32, t]);
                }
            }
            for i in 0..segs {
                let (a, b) = (ring_bases[i], ring_bases[i + 1]);
                for s in 0..sides {
                    let s2 = (s + 1) % sides;
                    mesh.indices.push([a + s as u32, b + s as u32, b + s2 as u32]);
                    mesh.indices.push([a + s as u32, b + s2 as u32, a + s2 as u32]);
                }
            }
        }
        let mut mat = Material::preset("cloth", color);
        mat.alpha = 0.85; // VQ3.9: softens strand cage over face
        Node::new(name).with_mesh(mesh, mat)
    }

    /// Renderable node: each strand as a thin tube of quads
    /// (camera-facing ribbon approximation, phase 1).
    pub fn to_node(&self, name: &str, color: Color, thickness: f32) -> Node {
        let mut mesh = Mesh::default();
        for strand in &self.strands {
            for w in strand.points.windows(2) {
                let dir = (w[1] - w[0]).normalize();
                let side = dir.cross(Vec3::new(0.0, 0.0, 1.0));
                let side = if side.length() < 0.1 {
                    dir.cross(Vec3::Y).normalize()
                } else { side.normalize() } * thickness;
                let base = mesh.positions.len() as u32;
                for p in [w[0] - side, w[0] + side, w[1] + side, w[1] - side] {
                    mesh.positions.push(p);
                    mesh.normals.push(Vec3::new(0.0, 0.0, 1.0));
                    mesh.uvs.push([0.5, 0.5]);
                }
                mesh.indices.push([base, base + 1, base + 2]);
                mesh.indices.push([base, base + 2, base + 3]);
            }
        }
        let mut mat = Material::preset("cloth", color);
        mat.alpha = 0.85; // VQ3.9: softens strand cage over face
        Node::new(name).with_mesh(mesh, mat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groom_covers_scalp_and_simulates() {
        let mut hair = HairSystem::groom(Vec3::ZERO, 1.0, 60, 1.2, 6);
        assert_eq!(hair.strands.len(), 60);
        assert!(hair.strands.iter().all(|s| s.root.y > 0.1));
        hair.wind = Vec3::new(3.0, 0.0, 0.0);
        hair.simulate(2.0);
        // Hair fell under gravity, blew sideways, stayed out of head,
        // and did not stretch apart.
        let avg_tip_x: f32 = hair.strands.iter().map(|s| s.tip().x).sum::<f32>() / 60.0;
        assert!(avg_tip_x > 0.05, "wind had no effect: {avg_tip_x}");
        for s in &hair.strands {
            assert!(s.max_stretch() < 1.35, "stretch {}", s.max_stretch());
            for p in &s.points[1..] {
                assert!(p.length() > 0.95, "inside head: {}", p.length());
            }
            assert!(s.tip().y < s.root.y + 0.2, "did not fall");
        }
        let node = hair.to_node("Hair", Color::rgb(0.2, 0.1, 0.05), 0.02);
        assert!(node.mesh.unwrap().indices.len() > 100);
    }

    #[test]
    fn ribbon_tapers_and_faces_camera() {
        let mut hair = HairSystem::groom(Vec3::ZERO, 1.0, 20, 1.2, 6);
        hair.simulate(0.5);
        let cam = Vec3::new(0.0, 1.0, 8.0);
        let node = hair.to_ribbon_node("Hair", Color::rgb(0.2,0.1,0.05),
                                       cam, 0.06, 0.01);
        let mesh = node.mesh.unwrap();
        // 20 strands x 6 segs x 4 tris (double-sided) = 480.
        assert_eq!(mesh.indices.len(), 20 * 6 * 4);
        // First segment wider than last segment of strand 0.
        let width = |base: usize| (mesh.positions[base + 1]
            - mesh.positions[base]).length();
        assert!(width(0) > width(5 * 4) * 2.0,
                "root {} tip {}", width(0), width(20));
        // Normals face the camera.
        assert!(mesh.normals.iter().all(|n| n.z > 0.3));
        // UV v runs root(0) -> tip(1).
        assert_eq!(mesh.uvs[0][1], 0.0);
        assert!((mesh.uvs[5 * 4 + 2][1] - 1.0).abs() < 1e-6);
        // Tube node: rings x sides vertices, closed sides.
        let tube = hair.to_tube_node("HairTube", Color::rgb(0.2,0.1,0.05), 5, 0.02);
        let tm = tube.mesh.unwrap();
        assert_eq!(tm.positions.len(), 20 * 7 * 5);
        assert_eq!(tm.indices.len(), 20 * 6 * 5 * 2);
        assert!(tm.normals.iter().all(|n| (n.length() - 1.0).abs() < 0.01));
    }

    #[test]
    fn strand_root_pinned() {
        let mut s = HairStrand::new(Vec3::Y, Vec3::new(0.0, -1.0, 0.0), 1.0, 5);
        for _ in 0..60 {
            s.step(1.0 / 60.0, Vec3::new(0.0, -9.8, 0.0), Vec3::new(5.0, 0.0, 0.0),
                   Vec3::ZERO, 0.4);
        }
        assert_eq!(s.points[0], Vec3::Y);
        assert!(s.tip().x > 0.1);
    }
}
