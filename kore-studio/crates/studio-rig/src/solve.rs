//! Rigs on a posed project: IK, then skins.

use crate::ik::{self, Chain, Joint};
use crate::skin::{auto_weights, bend, Bender};
use std::sync::{Arc, Mutex};
use studio_core::animation::{self, on_node};
use studio_core::glam::{Mat4, Quat, Vec3};
use studio_core::skeleton::{Ik, Influence, Place, Rig, Solver, Weights};
use studio_core::timeline::Property;
use studio_core::{AssetId, Command, MeshAsset, NodeId, NodeKind, Project};

/// How one IK chain ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Solved {
    pub rig: String,
    pub ik: String,
    pub met: bool,
    /// How far the end stays from the target; for `look_at` the angle in radians.
    pub missing: f32,
}

/// A target counts as met within this part of the length of the chain.
pub const MET: f32 = 1e-3;

pub fn matrix(p: &Place) -> Mat4 {
    Mat4::from_scale_rotation_translation(p.scale.into(), Quat::from_array(p.turn), p.at.into())
}

/// Turns the IK chains of all rigs of a posed copy. A chain whose target is
/// hidden, or with blend 0, does nothing.
pub fn solve(p: &mut Project) -> Vec<Solved> {
    let rigs = p.rigs().clone();
    let mut out = Vec::new();
    for (name, rig) in &rigs {
        for k in &rig.iks {
            let shown = p.scene().get(NodeId(k.target)).is_some_and(|n| n.visible);
            if k.blend <= 0.0 || !shown {
                continue;
            }
            if let Some((met, missing)) = solve_one(p, rig, k) {
                out.push(Solved { rig: name.clone(), ik: k.name.clone(), met, missing });
            }
        }
    }
    out
}

fn joint(p: &Project, rig: &Rig, bone: usize, before: Mat4) -> Option<Joint> {
    let b = &rig.bones[bone];
    let t = p.scene().get(NodeId(b.node))?.transform;
    let limit = b.limit.map(|l| (Quat::from_array(b.rest.turn), l));
    Some(Joint { before, at: t.translation, turn: t.rotation, scale: t.scale, limit })
}

/// What lies between a node and one above it, both left out.
fn between(p: &Project, node: u64, above: u64) -> Mat4 {
    let mut m = Mat4::IDENTITY;
    let mut at = p.scene().get(NodeId(node)).and_then(|n| n.parent);
    while let Some((id, n)) = at.filter(|id| id.0 != above).and_then(|id| Some((id, p.scene().get(id)?))) {
        debug_assert_ne!(id.0, above);
        m = n.transform.matrix() * m;
        at = n.parent;
    }
    m
}

fn put_turn(p: &mut Project, node: u64, from: Quat, to: Quat, blend: f32) {
    let turn = if blend >= 1.0 { to } else { from.slerp(to, blend) };
    if turn.is_finite() {
        animation::write(p, on_node(NodeId(node), Property::Rotation), turn.normalize().to_array());
    }
}

fn solve_one(p: &mut Project, rig: &Rig, k: &Ik) -> Option<(bool, f32)> {
    let moving = rig.chain(k);
    let nodes: Vec<u64> = moving.iter().map(|b| rig.bones[*b].node).collect();
    let base = p.scene().parent_world(NodeId(*nodes.first()?));
    let goal = p.scene().world(NodeId(k.target));
    let target = goal.w_axis.truncate();
    if k.solver == Solver::LookAt {
        let mut j = joint(p, rig, k.bone, Mat4::IDENTITY)?;
        let from = j.turn;
        let missing = ik::look_at(&mut j, &base, Vec3::from_array(k.aim).normalize(), target);
        put_turn(p, nodes[0], from, j.turn, k.blend);
        return Some((missing <= MET, missing));
    }
    let mut joints = Vec::new();
    for (i, b) in moving.iter().enumerate() {
        let before = if i == 0 { Mat4::IDENTITY } else { between(p, nodes[i], nodes[i - 1]) };
        joints.push(joint(p, rig, *b, before)?);
    }
    let end_node = rig.bones[k.bone].node;
    let end = joint(p, rig, k.bone, between(p, end_node, *nodes.last()?))?;
    let mut chain = Chain { base, joints, end };
    let length: f32 = chain.lengths().iter().sum();
    let from: Vec<Quat> = chain.joints.iter().map(|j| j.turn).collect();
    let pole = k.pole.map(|n| p.scene().world(NodeId(n)).w_axis.truncate());
    let missing = chain.solve(k.solver, target, pole);
    for ((node, from), j) in nodes.iter().zip(from).zip(&chain.joints) {
        put_turn(p, *node, from, j.turn, k.blend);
    }
    if k.turn {
        let above = ik::turn_of(&p.scene().parent_world(NodeId(end_node)));
        let to = above.inverse() * ik::turn_of(&goal);
        put_turn(p, end_node, chain.end.turn, to, k.blend);
    }
    Some((missing <= MET * length, missing))
}

// ------------------------------------------------------------ skins

/// Weights of a skinned object. Automatic ones are kept for the next frame.
pub fn weights_of(rig: &Arc<Rig>, node: u64, mesh: &Arc<MeshAsset>) -> Option<Arc<Vec<Influence>>> {
    struct Kept {
        rig: Arc<Rig>,
        node: u64,
        mesh: Arc<MeshAsset>,
        weights: Arc<Vec<Influence>>,
    }
    /// Skins kept, for all open projects together.
    const KEEP: usize = 64;
    static STORE: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
    let skin = rig.skins.get(&node)?;
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    // A rig that changed only in its poses or IK keeps its weights.
    let same = |k: &Kept| {
        let bones = Arc::ptr_eq(&k.rig, rig) || (k.rig.bones == rig.bones && k.rig.skins.get(&node) == Some(skin));
        k.node == node && Arc::ptr_eq(&k.mesh, mesh) && bones
    };
    if let Some(i) = store.iter().position(same) {
        let mut k = store.remove(i);
        k.rig = rig.clone();
        let out = k.weights.clone();
        store.push(k);
        return Some(out);
    }
    let weights = Arc::new(match &skin.weights {
        Weights::Auto { falloff } => auto_weights(rig, &matrix(&skin.bind), &mesh.data.positions, *falloff),
        Weights::Stored(all) => all.clone(),
    });
    store.push(Kept { rig: rig.clone(), node, mesh: mesh.clone(), weights: weights.clone() });
    if store.len() > KEEP {
        store.remove(0);
    }
    Some(weights)
}

/// For every bone, the matrix from the mesh at rest to the mesh as posed, both
/// in the space of the object.
pub fn palette(p: &Project, rig: &Rig, node: u64) -> Option<Vec<Mat4>> {
    let bind = matrix(&rig.skins.get(&node)?.bind);
    let back = p.scene().world(NodeId(node)).inverse();
    let rest: Vec<Mat4> = {
        // Matrices instead of places: exact also with skew.
        let mut all: Vec<Mat4> = Vec::new();
        for b in &rig.bones {
            let own = matrix(&b.rest);
            all.push(b.parent.map_or(own, |i| all[i] * own));
        }
        all
    };
    let world = |b: &studio_core::skeleton::Bone| p.scene().world(NodeId(b.node));
    let all: Vec<Mat4> = rig.bones.iter().zip(rest).map(|(b, r)| back * world(b) * r.inverse() * bind).collect();
    // An object or a bone of size 0 cannot be turned back.
    all.iter().all(|m| m.is_finite()).then_some(all)
}

/// A skin for the graphics card.
#[derive(Clone, Debug)]
pub struct Bent {
    /// Mesh of its own for this object, holding the triangles at rest.
    pub mesh: AssetId,
    pub weights: Arc<Vec<Influence>>,
    /// Rows of the matrix of each bone; or turn, shift and size when `dual`.
    pub bones: Vec<[[f32; 4]; 3]>,
    pub dual: bool,
}

fn skins(p: &Project) -> Vec<(Arc<Rig>, u64)> {
    p.rigs().values().flat_map(|r| r.skins.keys().map(|n| (r.clone(), *n))).collect()
}

/// Gives the node a mesh of its own in a copy made for one picture.
fn give_mesh(p: &mut Project, node: u64, mesh: Arc<MeshAsset>) -> Option<AssetId> {
    let NodeKind::Mesh { material, .. } = p.scene().get(NodeId(node))?.kind else { return None };
    let id = p.show_mesh(mesh);
    Command::SetKind { node: NodeId(node), to: NodeKind::Mesh { mesh: id, material } }.apply(p).ok()?;
    Some(id)
}

fn mesh_of(p: &Project, node: u64) -> Option<Arc<MeshAsset>> {
    match p.scene().get(NodeId(node))?.kind {
        NodeKind::Mesh { mesh, .. } => p.meshes().get(&mesh).cloned(),
        _ => None,
    }
}

/// Prepares a posed copy for skinning on the graphics card. The same project
/// always gets the same mesh ids, so meshes are sent to the card once.
pub fn bends(p: &mut Project) -> Vec<Bent> {
    let mut out = Vec::new();
    for (rig, node) in skins(p) {
        let Some((mesh, palette)) = mesh_of(p, node).zip(palette(p, &rig, node)) else { continue };
        let Some(weights) = weights_of(&rig, node, &mesh) else { continue };
        if weights.len() != mesh.data.positions.len() {
            continue;
        }
        let dual = rig.skins[&node].dual;
        if let Some(mesh) = give_mesh(p, node, mesh) {
            let bones = match Bender::new(&palette, dual) {
                Bender::Linear(all) => all.iter().map(|m| [0, 1, 2].map(|i| m.row(i).to_array())).collect(),
                Bender::Dual(all) => {
                    all.iter().map(|d| [d.turn.into(), d.shift.into(), d.scale.extend(0.0).into()]).collect()
                }
            };
            out.push(Bent { mesh, weights, bones, dual });
        }
    }
    out
}

/// Bends the skinned meshes of a posed copy on the processor.
pub fn bend_meshes(p: &mut Project) {
    for (rig, node) in skins(p) {
        let Some((mesh, palette)) = mesh_of(p, node).zip(palette(p, &rig, node)) else { continue };
        let Some(weights) = weights_of(&rig, node, &mesh) else { continue };
        if weights.len() != mesh.data.positions.len() {
            continue;
        }
        let data = bend(&mesh.data, &weights, &Bender::new(&palette, rig.skins[&node].dual));
        let aabb = data.aabb();
        // Numbers too large for a picture: better the mesh at rest than none.
        let usable = aabb.is_empty() || (aabb.min.is_finite() && aabb.max.is_finite());
        if usable && data.positions.iter().all(|p| p.iter().all(|v| v.is_finite())) {
            give_mesh(p, node, Arc::new(MeshAsset { name: mesh.name.clone(), source: mesh.source, data, aabb }));
        }
    }
}
