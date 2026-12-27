//! Rigs from Killer scripts and glTF skins, and the timeline of a stage.

use crate::Builder;
use killer_vm::stage::StageDef;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use studio_core::animation::free_name;
use studio_core::glam::{Mat4, Vec3};
use studio_core::skeleton::{Bone, Influence, Place, Rig, Skin, Weights};
use studio_core::timeline::{Cut, EffectKind, Target};
use studio_core::{AssetId, Command, NodeId, Project, Transform};

/// Rigs, clips, shots, cuts and effects of a stage, with the ids and names they
/// get in the project. Shots go after the ones the project has.
pub(crate) fn add_motion(
    b: &mut Builder,
    stage: &StageDef,
    project: &Project,
    nodes: &HashMap<u64, NodeId>,
    assets: &HashMap<AssetId, AssetId>,
) {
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
    let (old, new) = (project.timeline(), &stage.timeline);
    if new.is_empty() {
        return;
    }
    let begin = old.seconds();
    let mut clips: HashMap<&String, String> = HashMap::new();
    for (name, c) in &new.clips {
        let mut c = c.clone();
        let moved = |mut id: studio_core::timeline::TrackId| {
            id.target = match id.target {
                Target::Node(n) => Target::Node(node(n)),
                Target::Material(m) => Target::Material(assets.get(&AssetId(m)).map_or(m, |a| a.0)),
            };
            id
        };
        c.tracks = c.tracks.into_iter().map(|(id, keys)| (moved(id), keys)).collect();
        b.report.clips += 1;
        b.report.tracks += c.tracks.len();
        b.report.keys += c.tracks.values().map(Vec::len).sum::<usize>();
        let to = free_name(|n| old.clips.contains_key(n), name);
        b.after.push(Command::PutClip { name: to.clone(), to: Some(Box::new(c)) });
        clips.insert(name, to);
    }
    let mut shots: HashMap<&String, String> = HashMap::new();
    for (name, s) in &new.shots {
        let mut s = s.clone();
        s.camera = s.camera.map(node);
        for p in &mut s.plays {
            if let Some(to) = clips.get(&p.clip) {
                p.clip = to.clone();
            }
        }
        b.report.shots += 1;
        let to = free_name(|n| old.shots.contains_key(n), name);
        b.after.push(Command::PutShot { name: to.clone(), to: Some(Box::new(s)) });
        shots.insert(name, to);
    }
    if !new.cuts.is_empty() {
        let mut cuts = old.cuts.clone();
        cuts.extend(new.cuts.iter().map(|c| Cut { shot: shots.get(&c.shot).unwrap_or(&c.shot).clone(), ..*c }));
        b.after.push(Command::SetCuts(cuts));
    }
    if !new.effects.is_empty() {
        let mut all = old.effects.clone();
        for e in &new.effects {
            let mut e = e.clone();
            e.start += begin;
            e.follow = e.follow.map(node);
            if let EffectKind::Cape { hides, .. } = &mut e.kind {
                *hides = hides.map(node);
            }
            all.push(e);
        }
        b.after.push(Command::SetEffects(all));
    }
}

fn add_rig(b: &mut Builder, project: &Project, name: &str, r: Rig) {
    let made = |n: &str| b.after.iter().any(|c| matches!(c, Command::PutRig { name, .. } if name == n));
    let name = free_name(|n| project.rigs().contains_key(n) || made(n), name);
    b.after.push(Command::PutRig { name, to: Some(Arc::new(r)) });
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
    // A bone reaches to the middle of the bones below it.
    for i in 0..r.bones.len() {
        let below: Vec<Vec3> = r.bones.iter().filter(|b| b.parent == Some(i)).map(|b| b.rest.at.into()).collect();
        if !below.is_empty() {
            r.bones[i].tail = (below.iter().sum::<Vec3>() / below.len() as f32).into();
        }
    }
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
