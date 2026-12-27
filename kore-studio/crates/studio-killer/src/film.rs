//! The finished picture of a moment: poses from the timeline plus simulated
//! effects. The viewport, the film renderer and the tests all call
//! [`frame_at`]; it depends on nothing but the project and the time.

use killer_core::math::Vec3 as KVec3;
use killer_core::physics::{debris_node, spawn_debris, Cloth, World};
use killer_core::scene::{Color, Material as KMaterial, Mesh as KMesh, Node as KNode};
use std::sync::{Arc, LazyLock};
use studio_core::animation::{self, on_node, Frame};
use studio_core::glam::{Quat, Vec3};
use studio_core::timeline::{number, Effect, EffectKind, Property};
use studio_core::{Material, MeshAsset, MeshData, Node, NodeId, NodeKind, Project, Transform};

pub fn vec3(v: KVec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

pub fn rgb(c: Color) -> [f32; 3] {
    [c.r, c.g, c.b]
}

pub fn placed(t: &killer_core::scene::Transform) -> Transform {
    let r = t.rotation;
    Transform { translation: vec3(t.position), rotation: Quat::from_xyzw(r.x, r.y, r.z, r.w), scale: vec3(t.scale) }
}

pub fn mesh_data(mesh: &KMesh) -> MeshData {
    MeshData {
        positions: mesh.positions.iter().map(|v| [v.x, v.y, v.z]).collect(),
        normals: mesh.normals.iter().map(|v| [v.x, v.y, v.z]).collect(),
        uvs: (0..mesh.positions.len()).map(|i| mesh.uv(i)).collect(),
        indices: mesh.indices.iter().flatten().copied().collect(),
    }
}

pub fn painted(name: &str, m: &KMaterial) -> Material {
    Material {
        name: name.into(),
        color: rgb(m.color),
        emissive: rgb(m.emissive),
        roughness: m.roughness,
        metallic: m.metallic,
        specular: m.specular,
        clearcoat: m.clearcoat,
        subsurface: m.subsurface,
        ao: m.ao,
        normal_strength: m.normal_strength,
        height: m.height,
        variation: m.variation,
        noise_scale: m.noise_scale,
        seed: m.seed,
    }
}

/// The film at `t` seconds, effects included.
pub fn frame_at(project: &Project, t: f32) -> Frame {
    let mut f = animation::frame_at(project, t);
    add_effects(&mut f.first, t);
    if let Some((p, _)) = &mut f.second {
        add_effects(p, t);
    }
    f
}

/// Puts the effects running at movie time `t` into a posed copy.
fn add_effects(p: &mut Project, t: f32) {
    let timeline = p.shared_timeline();
    for e in &timeline.effects {
        let local = t - e.start;
        if !(0.0..=e.seconds).contains(&local) {
            continue;
        }
        let base = e.follow.map_or(Vec3::ZERO, |n| p.scene().world(NodeId(n)).w_axis.truncate());
        let at = KVec3::new(base.x + e.at[0], base.y + e.at[1], base.z + e.at[2]);
        if let EffectKind::Cape { hides: Some(node), .. } = e.kind {
            animation::write(p, on_node(NodeId(node), Property::Visible), number(0.0));
        }
        if let Some(node) = simulate(e, local, at) {
            show(p, e, &node);
        }
    }
}

fn simulate(e: &Effect, local: f32, at: KVec3) -> Option<KNode> {
    let color = |c: [f32; 3]| Color::rgb(c[0], c[1], c[2]);
    let wind = |w: [f32; 3]| KVec3::new(w[0], w[1], w[2]);
    match &e.kind {
        // The project was loaded, so the preset exists; if not, nothing is shown.
        EffectKind::Particles { preset } => killer_vm::content::effect_node(preset, e.seed, local, at).ok(),
        EffectKind::Debris { count, power, gravity, color: c } => {
            let mut world = World::new();
            world.gravity = KVec3::new(0.0, -gravity, 0.0);
            for body in spawn_debris(at, *count as usize, e.seed, *power) {
                world.add(body);
            }
            world.advance(local);
            Some(debris_node(&world.bodies, color(*c)))
        }
        EffectKind::Cape { size, grid, wind: w, color: c, .. } => {
            let mut cloth = Cloth::cape(at, size[0], size[1], grid[0] as usize, grid[1] as usize);
            cloth.wind = wind(*w);
            cloth.simulate_to(local, |_| at);
            Some(cloth.to_node("Cloth", color(*c)))
        }
    }
}

/// Particles and debris share one mesh and are scaled, so that the graphics
/// card does not get new triangles for every frame.
fn show(p: &mut Project, e: &Effect, top: &KNode) {
    static PARTICLE: LazyLock<Arc<MeshAsset>> = LazyLock::new(|| asset("particle", &KMesh::sphere(1.0, 10, 7)));
    static BOX: LazyLock<Arc<MeshAsset>> = LazyLock::new(|| asset("debris", &KMesh::box_mesh(KVec3::ONE)));
    let group = p.show_node(None, Node::new(&e.name, NodeKind::Group));
    let mut shared = None;
    let mut paints: Vec<(KMaterial, studio_core::AssetId)> = Vec::new();
    for n in std::iter::once(top).chain(&top.children) {
        let (Some(mesh), Some(material)) = (&n.mesh, &n.material) else { continue };
        let mut transform = placed(&n.transform);
        let unit = match e.kind {
            EffectKind::Particles { .. } if n.name.starts_with("Particle") => Some((&PARTICLE, 1.0)),
            EffectKind::Debris { .. } => Some((&BOX, 0.5)),
            _ => None,
        };
        let mesh = match unit {
            Some((unit, half)) => {
                let (lo, hi) = mesh.bounds();
                // A coarse sphere does not reach its radius sideways; its poles do.
                let size = if half == 1.0 { Vec3::splat(hi.y) } else { vec3(hi - lo) };
                transform.scale *= size;
                *shared.get_or_insert_with(|| p.show_mesh((*unit).clone()))
            }
            None => p.show_mesh(asset(&n.name, mesh)),
        };
        let known = paints.iter().find(|(m, _)| m == material).map(|(_, id)| *id);
        let material = known.unwrap_or_else(|| {
            let id = p.show_material(painted(&e.name, material));
            paints.push((*material, id));
            id
        });
        p.show_node(Some(group), Node::new(&n.name, NodeKind::Mesh { mesh, material }).with_transform(transform));
    }
}

fn asset(name: &str, mesh: &KMesh) -> Arc<MeshAsset> {
    let mut data = mesh_data(mesh);
    data.fix_winding();
    let empty = || MeshAsset::imported(name, MeshData::default()).expect("an empty mesh is valid");
    // A simulation that ran away gives nothing instead of a crash.
    Arc::new(MeshAsset::imported(name, data).unwrap_or_else(|_| empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const FILM: &str = "let hero = studio.group(\"Hero\", at = [2, 0, 0])
let stiff = studio.object(\"Cape\", parent = hero, shape = \"cube\")
studio.effect(\"Portal\", particles = \"void_portal\", at = [0, 2, 0], seed = 3, start = 1, for = 2)
studio.effect(\"Rocks\", debris = 12, power = 3, seed = 5, start = 0.5, for = 3, color = \"stone\")
studio.effect(\"Cloak\", cape = [1.7, 2.3], wind = [1, 0, -2], of = hero, hides = stiff, at = [0, 2.7, -0.3], for = 9)
";

    fn film() -> Project {
        let stage = killer_vm::run_killer_stage(FILM).unwrap();
        assert_eq!(killer_vm::run_killer_stage(&stage.to_killer()).unwrap(), stage);
        crate::build(&stage, BTreeMap::new()).unwrap()
    }

    #[test]
    fn effects_run_in_their_time_and_leave_the_project_alone() {
        let p = film();
        let shown = |t: f32| {
            let f = frame_at(&p, t).first;
            f.scene().validate().unwrap();
            ["Portal", "Rocks", "Cloak"].map(|n| f.scene().find_by_name(n).is_some())
        };
        assert_eq!(shown(0.2), [false, false, true]);
        assert_eq!(shown(1.5), [true, true, true]);
        assert_eq!(shown(3.4), [false, true, true]);
        let f = frame_at(&p, 1.5).first;
        assert!(!f.scene().get(NodeId(2)).unwrap().visible, "the stiff cape is hidden");
        let cloak = f.scene().find_by_name("Cloak").unwrap();
        let b = f.bounds(&[cloak]);
        assert!((b.center().x - 2.0).abs() < 1.5 && b.max.y < 3.0, "{b:?} hangs on the hero");
        assert_eq!(p, film());
    }

    #[test]
    fn c4_effects_are_the_same_every_time() {
        let p = film();
        let wanted: Vec<Frame> = [2.0, 0.7, 1.4].iter().map(|t| frame_at(&p, *t)).collect();
        for (t, want) in [2.0, 0.7, 1.4].iter().zip(&wanted).rev() {
            assert_eq!(frame_at(&p, *t), *want);
        }
    }

    #[test]
    fn scaled_particles_have_the_size_of_the_original_ones() {
        let p = film();
        let f = frame_at(&p, 1.8).first;
        let want = killer_vm::content::effect_node("void_portal", 3, 0.8, KVec3::new(0.0, 2.0, 0.0)).unwrap();
        let group = f.scene().find_by_name("Portal").unwrap();
        let shown = &f.scene().get(group).unwrap().children;
        assert_eq!(shown.len(), want.children.len());
        for (id, n) in shown.iter().zip(&want.children) {
            let b = f.bounds(&[*id]);
            let mut w = studio_core::Aabb::EMPTY;
            let t = placed(&n.transform);
            n.mesh.as_ref().unwrap().positions.iter().for_each(|v| w.include(t.matrix().transform_point3(vec3(*v))));
            // Boxes of turned rings are larger than the rings; particles are not turned.
            if n.name.starts_with("Particle") {
                assert!((b.min - w.min).length() < 1e-4 && (b.max - w.max).length() < 1e-4, "{}", n.name);
            }
        }
    }
}
