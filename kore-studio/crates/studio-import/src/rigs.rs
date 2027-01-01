//! Rigs from Killer scripts and glTF skins, and the timeline of a stage.

use crate::Builder;
use killer_core::scene::Node as KNode;
use killer_vm::stage::StageDef;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use studio_core::animation::free_name;
use studio_core::glam::{Mat4, Vec3};
use studio_core::skeleton::{Bone, Influence, Place, Rig, Skin, Weights};
use studio_core::{Command, NodeId, Project, Transform};
use studio_killer::film::placed;

/// Rigs of a stage, with the ids they get in the project (clips, shots and
/// effects go through `stage_timeline`).
pub(crate) fn add_motion(b: &mut Builder, stage: &StageDef, project: &Project, nodes: &HashMap<u64, NodeId>) {
    let node = |id: u64| nodes.get(&id).map_or(id, |n| n.0);
    for (name, r) in &stage.rigs {
        let mut r = r.clone();
        r.root = node(r.root);
        r.bones.iter_mut().for_each(|b| b.node = node(b.node));
        for k in &mut r.iks {
            k.target = node(k.target);
            k.pole = k.pole.map(node);
        }
        r.skins = r.skins.into_iter().map(|(n, s)| (node(n), s)).collect();
        add_rig(b, project, name, r);
    }
}

fn add_rig(b: &mut Builder, project: &Project, name: &str, r: Rig) {
    let made = |n: &str| b.after.iter().any(|c| matches!(c, Command::PutRig { name, .. } if name == n));
    let name = free_name(|n| project.rigs().contains_key(n) || made(n), name);
    b.after.push(Command::PutRig { name, to: Some(Arc::new(r)) });
}

/// A bone reaches to the middle of the bones below it.
fn add_tails(r: &mut Rig) {
    for i in 0..r.bones.len() {
        let below: Vec<Vec3> = r.bones.iter().filter(|b| b.parent == Some(i)).map(|b| b.rest.at.into()).collect();
        if !below.is_empty() {
            r.bones[i].tail = (below.iter().sum::<Vec3>() / below.len() as f32).into();
        }
    }
}

/// Joints of parts that disagree by more than this belong to different rigs.
const SAME_JOINT: f32 = 1e-3;

/// Skin of a ClickNMix character that bends between its parts (`hero.skin`, the
/// arms, legs and trunk of `hero.human`): one rig, whose bones are the parts.
/// Dual quaternions keep joints round, where ClickNMix pushes the skin outwards.
pub(crate) fn add_part_skins(b: &mut Builder, project: &Project, rest: &KNode, parts: &HashMap<String, NodeId>) {
    /// Every node from the top down: name, place below the character, node.
    fn walk<'a>(n: &'a KNode, above: Mat4, out: &mut Vec<(&'a KNode, Mat4)>) {
        for c in &n.children {
            let m = above * placed(&c.transform).matrix();
            out.push((c, m));
            walk(c, m, out);
        }
    }
    let mut all = Vec::new();
    walk(rest, Mat4::IDENTITY, &mut all);
    let Some(root) = parts.get(&rest.name) else { return };

    // Where the joints are at rest, by name. A part that needs them elsewhere starts another rig.
    type Group<'a> = (HashMap<&'a str, Mat4>, Vec<(&'a KNode, Mat4)>);
    let mut groups: Vec<Group> = Vec::new();
    for (n, place) in &all {
        let Some(skin) = &n.skin else { continue };
        let joints: Vec<(&str, Mat4)> = skin
            .joints
            .iter()
            .map(|j| (j.name.as_str(), *place * Mat4::from_cols_array_2d(&j.bind_rel.cols)))
            .collect();
        if let Some((name, _)) = joints.iter().find(|(name, _)| *name == rest.name || !parts.contains_key(*name)) {
            b.skip(format!("skin of {:?}: {name:?} cannot be a joint", n.name));
            continue;
        }
        let fits = |g: &Group| {
            joints.iter().all(|(name, m)| g.0.get(name).is_none_or(|o: &Mat4| o.abs_diff_eq(*m, SAME_JOINT)))
        };
        let at = groups.iter().position(fits).unwrap_or_else(|| {
            groups.push(Group::default());
            groups.len() - 1
        });
        for (name, m) in joints {
            groups[at].0.entry(name).or_insert(m);
        }
        groups[at].1.push((*n, *place));
    }

    for (joints, skinned) in groups {
        let mut r = Rig { root: root.0, ..Rig::default() };
        let mut places: Vec<Mat4> = Vec::new();
        // From the top down, so that the bone above comes first.
        bones_below(rest, None, &joints, parts, &mut r, &mut places);
        for (n, place) in skinned {
            let (Some(skin), Some(id)) = (&n.skin, parts.get(&n.name)) else { continue };
            let index: Vec<u16> = skin.joints.iter().map(|j| r.bone(&j.name).unwrap_or(0) as u16).collect();
            let weights = skin
                .weights
                .iter()
                .map(|w| Influence::from_any(index.iter().copied().zip(w.iter().copied()), index[0]));
            let bind = place_of(&place);
            r.skins.insert(id.0, Skin { weights: Weights::Stored(weights.collect()), dual: true, bind });
        }
        add_tails(&mut r);
        match r.check() {
            Ok(()) => add_rig(b, project, &format!("{} skin", rest.name), r),
            Err(e) => b.skip(format!("skin of {:?}: {e}", rest.name)),
        }
    }
}

fn place_of(m: &Mat4) -> Place {
    let t = Transform::from_matrix(m);
    Place { at: t.translation.into(), turn: t.rotation.into(), scale: t.scale.into() }
}

/// Bones for all parts that are joints; the first part with a name counts.
fn bones_below(
    n: &KNode,
    above: Option<usize>,
    joints: &HashMap<&str, Mat4>,
    parts: &HashMap<String, NodeId>,
    r: &mut Rig,
    places: &mut Vec<Mat4>,
) {
    for c in &n.children {
        let mut own = above;
        if let (Some(m), None) = (joints.get(c.name.as_str()), r.bone(&c.name)) {
            let local = above.map_or(*m, |p| places[p].inverse() * *m);
            own = Some(r.bones.len());
            places.push(*m);
            r.bones.push(Bone {
                name: c.name.clone(),
                node: parts[&c.name].0,
                parent: above,
                rest: place_of(&local),
                tail: [0.0; 3],
                radius: [0.0; 2],
                limit: None,
            });
        }
        bones_below(c, own, joints, parts, r, places);
    }
}

/// Objects of a glTF node that has a skin, with the weights of each.
pub(crate) type Skinned = (NodeId, Vec<Influence>);

/// A glTF skin: its joints (as studio nodes) with their inverse bind matrices.
pub(crate) struct GltfSkin {
    pub name: String,
    pub joints: Vec<(NodeId, String, Mat4)>,
    pub objects: Vec<Skinned>,
}

/// The rest pose is the bind pose, in the space of the mesh. `parents` gives the
/// node above every new node.
pub(crate) fn add_gltf_skin(b: &mut Builder, project: &Project, s: GltfSkin, parents: &HashMap<NodeId, NodeId>) {
    let joint_of: HashMap<NodeId, usize> = s.joints.iter().enumerate().map(|(i, j)| (j.0, i)).collect();
    if joint_of.len() != s.joints.len() || s.joints.is_empty() {
        return b.skip(format!("skin {:?}: it names a joint twice or has none", s.name));
    }
    let above = |i: usize| {
        let mut at = parents.get(&s.joints[i].0);
        while let Some(n) = at {
            if let Some(j) = joint_of.get(n) {
                return Some(*j);
            }
            at = parents.get(n);
        }
        None
    };
    // Joints may come in any order; bones go from the top down.
    let mut order: Vec<usize> = Vec::new();
    let mut new = vec![usize::MAX; s.joints.len()];
    while order.len() < s.joints.len() {
        for i in 0..s.joints.len() {
            if new[i] == usize::MAX && above(i).is_none_or(|p| new[p] != usize::MAX) {
                new[i] = order.len();
                order.push(i);
            }
        }
    }
    let rest: Vec<Mat4> = s.joints.iter().map(|j| j.2.inverse()).collect();
    if rest.iter().any(|m| !m.is_finite()) {
        return b.skip(format!("skin {:?}: a bind matrix cannot be inverted", s.name));
    }
    let mut r = Rig { root: b.root.0, ..Rig::default() };
    for &i in &order {
        let parent = above(i);
        let local = parent.map_or(rest[i], |p| rest[p].inverse() * rest[i]);
        let t = Transform::from_matrix(&local);
        if !t.matrix().abs_diff_eq(local, 1e-3) {
            b.skip(format!("skin {:?}: skewed bind matrices (the nearest place is used)", s.name));
        }
        let mut name = s.joints[i].1.clone();
        if name.is_empty() {
            name = format!("Joint {i}");
        }
        let name = free_name(|n| r.bones.iter().any(|b| b.name == n), &name);
        let rest = Place { at: t.translation.into(), turn: t.rotation.into(), scale: t.scale.into() };
        let node = s.joints[i].0 .0;
        r.bones.push(Bone {
            name,
            node,
            parent: parent.map(|p| new[p]),
            rest,
            tail: [0.0; 3],
            radius: [0.0; 2],
            limit: None,
        });
    }
    add_tails(&mut r);
    let moved = |v: &Influence| {
        let used = v.bones.iter().zip(v.weights).filter(|(_, w)| *w > 0.0);
        Influence::from_any(used.filter_map(|(b, w)| Some((*new.get(usize::from(*b))? as u16, w))), 0)
    };
    let skins: BTreeMap<u64, Skin> = s
        .objects
        .iter()
        .map(|(n, w)| (n.0, Skin { weights: Weights::Stored(w.iter().map(moved).collect()), ..Skin::default() }))
        .collect();
    r.skins = skins;
    if let Err(e) = r.check() {
        return b.skip(format!("skin {:?}: {e}", s.name));
    }
    let name = if s.name.is_empty() { "Skin" } else { &s.name };
    add_rig(b, project, name, r);
}
