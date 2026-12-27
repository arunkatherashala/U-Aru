//! Poses and clips on rigs.

use std::collections::BTreeMap;
use studio_core::glam::{Quat, Vec3};
use studio_core::skeleton::{Bend, Bone, Ik, Pose, Rig, NO_TURN};
use studio_core::timeline::{vector, Clip, Key, Property, Target, TrackId};
use studio_core::{NodeId, Project, Transform};

/// The pose the bones have now, relative to rest. Bones at rest are left out.
pub fn capture(p: &Project, rig: &Rig) -> Pose {
    let mut out = Pose::new();
    for b in &rig.bones {
        let Some(t) = p.scene().get(NodeId(b.node)).map(|n| n.transform) else { continue };
        let mut bend = b.bend_of(t.translation.to_array(), t.rotation.to_array());
        // Noise of the solver is not part of a pose.
        if Vec3::from_array(bend.shift).length() < 1e-5 {
            bend.shift = [0.0; 3];
        }
        if Quat::from_array(bend.turn).angle_between(Quat::IDENTITY) < 1e-4 {
            bend.turn = NO_TURN;
        }
        if bend != Bend::default() {
            out.insert(b.name.clone(), bend);
        }
    }
    out
}

/// Places of all bones in a pose; the size of each node is kept.
pub fn bend_scene(p: &Project, rig: &Rig, pose: &Pose) -> Vec<(NodeId, Transform)> {
    rig.bones
        .iter()
        .filter_map(|b| {
            let now = p.scene().get(NodeId(b.node))?.transform;
            let to = b.bent(&pose.get(&b.name).copied().unwrap_or_default());
            let (translation, rotation) = (Vec3::from_array(to.at), Quat::from_array(to.turn));
            Some((NodeId(b.node), Transform { translation, rotation, scale: now.scale }))
        })
        .collect()
}

/// A clip for another rig, and what could not be taken over.
#[derive(Clone, Debug, PartialEq)]
pub struct Retargeted {
    pub clip: Clip,
    pub skipped: Vec<String>,
}

/// Moves a clip from one rig to another with the same names of bones and IK
/// chains. Turns away from rest are kept; ways are scaled with the leg length.
pub fn retarget(clip: &Clip, from: &Rig, to: &Rig) -> Retargeted {
    let size = leg_length(to) / leg_length(from).max(1e-6);
    let mut out = Retargeted { clip: Clip { seconds: clip.seconds, ..Clip::default() }, skipped: Vec::new() };
    let mut skip = |what: String| {
        if !out.skipped.contains(&what) {
            out.skipped.push(what);
        }
    };
    let (rest_a, rest_b) = (from.rest_places(), to.rest_places());
    // The target of a chain rests where the end of the chain rests.
    let as_bone = |rig: &Rig, rest: &[studio_core::skeleton::Place], k: &Ik| Bone {
        rest: rest[k.bone],
        ..rig.bones[k.bone].clone()
    };
    let mut tracks: BTreeMap<TrackId, Vec<Key>> = BTreeMap::new();
    for (id, keys) in &clip.tracks {
        let Target::Node(node) = id.target else {
            skip("tracks of materials".into());
            continue;
        };
        let pair = if node == from.root {
            let still = Bone { rest: Default::default(), ..from.bones[0].clone() };
            Some((still.clone(), still, to.root))
        } else if let Some(a) = from.bones.iter().find(|b| b.node == node) {
            to.bone(&a.name).map(|i| (a.clone(), to.bones[i].clone(), to.bones[i].node))
        } else if let Some(a) = from.iks.iter().find(|k| k.target == node) {
            to.ik(&a.name).map(|b| (as_bone(from, &rest_a, a), as_bone(to, &rest_b, b), b.target))
        } else {
            skip(format!("node {node}: it is not part of the rig"));
            continue;
        };
        let Some((a, b, node)) = pair else {
            let name = from.bones.iter().find(|b| b.node == node).map(|b| &b.name);
            let name = name.or_else(|| from.iks.iter().find(|k| k.target == node).map(|k| &k.name));
            skip(format!("{:?}: the other rig has no such bone or chain", name.map_or("", |n| n)));
            continue;
        };
        let value = |v: [f32; 4]| match id.property {
            Property::Rotation => b.bent(&a.bend_of(a.rest.at, v)).turn,
            Property::Position => {
                let bend = a.bend_of([v[0], v[1], v[2]], a.rest.turn);
                vector(b.bent(&Bend { shift: bend.shift.map(|s| s * size), ..bend }).at)
            }
            _ => v,
        };
        let keys = keys.iter().map(|k| Key { value: value(k.value), ..*k }).collect();
        tracks.insert(TrackId { target: Target::Node(node), property: id.property }, keys);
    }
    out.clip.tracks = tracks;
    out
}

/// Longest way down from the first bone, at rest.
fn leg_length(rig: &Rig) -> f32 {
    let mut way: Vec<f32> = Vec::new();
    for b in &rig.bones {
        way.push(b.parent.map_or(0.0, |p| way[p] + Vec3::from_array(b.rest.at).length()));
    }
    // The IK chain of a foot is the best measure, when there is one.
    let of = |k: &Ik| way[k.bone] - rig.chain(k).first().map_or(0.0, |i| way[*i]);
    let foot = rig.iks.iter().filter(|k| k.name.to_lowercase().contains("foot")).map(of).fold(0.0, f32::max);
    let longest = way.iter().copied().fold(0.0, f32::max);
    match (foot > 0.0, longest > 0.0) {
        (true, _) => foot,
        (false, true) => longest,
        _ => 1.0,
    }
}
