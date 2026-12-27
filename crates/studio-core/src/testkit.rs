//! Seeded random projects and commands for property tests in all crates.

use crate::*;
use glam::{Quat, Vec3};
use std::sync::Arc;

/// SplitMix64.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
    pub fn vec3(&mut self, s: f32) -> Vec3 {
        Vec3::new(self.range(-s, s), self.range(-s, s), self.range(-s, s))
    }
    pub fn color(&mut self) -> [f32; 3] {
        [self.unit(), self.unit(), self.unit()]
    }
}

const NAMES: [&str; 6] = ["Hero", "Castle", "line\nbreak", "", "పండు", "# hash = \"quote\""];

pub fn random_transform(r: &mut Rng) -> Transform {
    let axis = r.vec3(1.0).try_normalize().unwrap_or(Vec3::Y);
    Transform {
        translation: r.vec3(20.0),
        rotation: Quat::from_axis_angle(axis, r.range(-3.0, 3.0)),
        scale: Vec3::new(r.range(0.1, 3.0), r.range(0.1, 3.0), r.range(0.1, 3.0)),
    }
}

fn random_node(p: &Project, r: &mut Rng) -> Option<NodeId> {
    let ids: Vec<NodeId> = p.scene().iter().map(|(id, _)| id).collect();
    (!ids.is_empty()).then(|| ids[r.below(ids.len())])
}

fn random_kind(p: &Project, r: &mut Rng) -> NodeKind {
    let meshes: Vec<_> = p.meshes().keys().copied().collect();
    let mats: Vec<_> = p.materials().keys().copied().collect();
    match r.below(5) {
        0 => NodeKind::Group,
        1 => NodeKind::Light(Light {
            kind: if r.below(2) == 0 { LightKind::Point } else { LightKind::Directional },
            color: r.color(),
            intensity: r.range(0.0, 5.0),
            radius: r.unit(),
            specular: r.below(2) == 0,
            casts_shadow: r.below(2) == 0,
        }),
        2 => NodeKind::Camera(CameraData { fov_y_degrees: r.range(10.0, 90.0), near: r.range(0.01, 1.0) }),
        _ if meshes.is_empty() || mats.is_empty() => NodeKind::Group,
        _ => NodeKind::Mesh { mesh: meshes[r.below(meshes.len())], material: mats[r.below(mats.len())] },
    }
}

fn random_mesh(r: &mut Rng) -> MeshAsset {
    match r.below(4) {
        0 => MeshAsset::primitive(Primitive::Cube { size: r.range(0.1, 4.0) }),
        1 => MeshAsset::primitive(Primitive::Sphere { radius: r.range(0.1, 2.0), segments: 8, rings: 5 }),
        2 => MeshAsset::primitive(Primitive::Plane { size: 3.0, subdivisions: 2 }),
        _ => {
            let mut d = Primitive::DEFAULT_CUBE.build();
            d.positions.iter_mut().for_each(|p| p[1] += r.unit());
            MeshAsset::imported("imported", d).expect("valid mesh")
        }
    }
}

fn random_material(r: &mut Rng) -> Material {
    let mut s = [0.0; 11];
    s.iter_mut().for_each(|v| *v = r.unit());
    Material::from_parts(NAMES[r.below(NAMES.len())].into(), r.color(), r.color(), s)
}

/// A random edit. Some are illegal on purpose (cycles, assets in use).
pub fn random_command(p: &Project, r: &mut Rng) -> Command {
    let name = NAMES[r.below(NAMES.len())].to_string();
    let node = random_node(p, r).unwrap_or(NodeId(1));
    let parent = if r.below(3) == 0 { None } else { random_node(p, r) };
    let room = p.scene().siblings(parent).map_or(0, |s| s.len());
    match r.below(14) {
        0 | 1 => Command::SetTransform { node, to: random_transform(r) },
        2 => Command::SetName { node, to: name },
        3 => Command::SetVisible { node, to: r.below(2) == 0 },
        4 => Command::SetKind { node, to: random_kind(p, r) },
        5..=7 => {
            let id = p.scene().next_id();
            let n = Node::new(name, random_kind(p, r)).with_transform(random_transform(r));
            Command::Insert { parent, index: r.below(room + 1), tree: Subtree::single(id, n) }
        }
        8 => Command::Remove { node },
        9 => Command::Reparent { node, parent, index: r.below(room + 1) },
        10 => {
            let id = if r.below(2) == 0 { p.next_asset_id() } else { AssetId(1 + r.below(6) as u64) };
            Command::PutMesh { id, to: (r.below(4) > 0).then(|| Arc::new(random_mesh(r))) }
        }
        11 => {
            let id = if r.below(2) == 0 { p.next_asset_id() } else { AssetId(1 + r.below(6) as u64) };
            Command::PutMaterial { id, to: (r.below(4) > 0).then(|| random_material(r)) }
        }
        12 => {
            let mut s = *p.settings();
            s.ambient = r.unit();
            s.frames = 1 + r.below(500) as u32;
            s.active_camera = random_node(p, r);
            s.background = Background::Radial { center: r.color(), edge: r.color() };
            Command::SetSettings(s)
        }
        _ => Command::Batch(vec![
            Command::SetProjectName(name),
            Command::SetTransform { node, to: random_transform(r) },
            Command::Reparent { node, parent, index: 0 },
        ]),
    }
}

pub fn random_project(seed: u64) -> Project {
    let mut r = Rng::new(seed);
    let mut p = sample_project("random");
    for _ in 0..40 {
        let c = random_command(&p, &mut r);
        let _ = c.apply(&mut p);
    }
    p
}

/// A grid of spheres with about `triangles` unique (not instanced) triangles.
pub fn heavy_project(triangles: usize) -> Project {
    let mut p = sample_project("heavy");
    let (segments, rings) = (50u32, 26u32);
    let each = (segments * 2 * (rings - 1)) as usize;
    let count = triangles.div_ceil(each);
    let side = (count as f32).sqrt().ceil() as usize;
    for i in 0..count {
        let (mesh, node) = (p.next_asset_id(), p.scene().next_id());
        let mut d = Primitive::Sphere { radius: 0.4, segments, rings }.build();
        d.positions.iter_mut().for_each(|v| v[1] *= 1.0 + i as f32 * 0.01);
        let at = Vec3::new((i % side) as f32 - side as f32 / 2.0, 0.6, (i / side) as f32 - side as f32 / 2.0);
        let kind = NodeKind::Mesh { mesh, material: AssetId(5 + (i % 2) as u64) };
        let index = p.scene().roots().len();
        Command::Batch(vec![
            Command::PutMesh { id: mesh, to: Some(Arc::new(MeshAsset::imported("s", d).expect("valid mesh"))) },
            Command::Insert {
                parent: None,
                index,
                tree: Subtree::single(node, Node::new(format!("S{i}"), kind).with_transform(Transform::at(at))),
            },
        ])
        .apply(&mut p)
        .expect("heavy project");
    }
    p
}

/// Small fixed scene for tests: floor, cube, sphere, sun and camera. New projects
/// start from `killer/studio/starter.killer`, not from this.
pub fn sample_project(name: impl Into<String>) -> Project {
    let mut p = Project::new(name);
    let mut add = |node: Node| {
        let id = p.scene.next_id();
        p.scene.nodes.insert(id, node);
        p.scene.roots.push(id);
    };
    let mesh = |m, mat| NodeKind::Mesh { mesh: AssetId(m), material: AssetId(mat) };
    add(Node::new("Floor", mesh(1, 4)));
    add(Node::new("Cube", mesh(2, 5)).with_transform(Transform::at(Vec3::new(-0.9, 0.5, 0.0))));
    add(Node::new("Sphere", mesh(3, 6)).with_transform(Transform::at(Vec3::new(0.7, 0.5, 0.3))));
    add(Node::new("Sun", NodeKind::Light(Light::default()))
        .with_transform(Transform::looking_at(Vec3::new(3.0, 6.0, 2.5), Vec3::ZERO)));
    add(Node::new("Camera", NodeKind::Camera(CameraData::default()))
        .with_transform(Transform::looking_at(Vec3::new(3.4, 2.4, 5.2), Vec3::new(0.0, 0.4, 0.0))));
    p.settings.active_camera = Some(NodeId(5));
    for (id, prim) in [(1, Primitive::DEFAULT_PLANE), (2, Primitive::DEFAULT_CUBE), (3, Primitive::DEFAULT_SPHERE)] {
        p.meshes.insert(AssetId(id), Arc::new(MeshAsset::primitive(prim)));
    }
    let floor = Material { roughness: 0.85, ..Material::colored("Floor", [0.42, 0.43, 0.46]) };
    let cube = Material { roughness: 0.35, ..Material::colored("Cube", [0.86, 0.38, 0.16]) };
    let sphere = Material { roughness: 0.22, clearcoat: 0.8, ..Material::colored("Sphere", [0.12, 0.42, 0.82]) };
    for (id, m) in [(4, floor), (5, cube), (6, sphere)] {
        p.materials.insert(AssetId(id), m);
    }
    p
}
