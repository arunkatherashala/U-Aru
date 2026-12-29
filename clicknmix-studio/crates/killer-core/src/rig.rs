//! Killer skeletal rig (roadmap A4: bone authoring in Killer).
//!
//! Bones are authored in `.killer` (`hero.bone(name, parent, x,y,z)`)
//! and live in the scene graph as empty nodes named `bone:<name>`, so
//! a bone called `chest` never collides with a part called `Chest`.
//! `hero.bind(part, bone, 1.0)` rigidly reparents the part under the
//! bone, preserving its rest world transform, so bone keys
//! (`hero.bone_key(clip, bone, time, rx,ry,rz)`) drive the part and
//! its whole subtree hierarchically — FK through the node hierarchy,
//! composing with ordinary part keys, additive layers, breathing and
//! facial animation. Fractional bind weights are skinning-weight
//! records for the future skinning step (A10); they do not move the
//! part yet. No bones authored = existing movies byte-identical.

use crate::math::{Quat, Vec3};
use crate::scene::Node;

/// Scene-node name for a bone. The `bone:` prefix keeps bones in
/// their own namespace: clip tracks authored with `hero.key` resolve
/// part names first and fall back to `bone:<name>`, while
/// `hero.bone_key` always targets the bone.
pub fn bone_node_name(bone: &str) -> String {
    format!("bone:{bone}")
}

/// Standard humanoid skeleton (roadmap A4 `hero.rig_humanoid()`):
/// (bone, parent, default offset from parent). Offsets match the
/// TitanX proportions; the VM re-derives them from conventional part
/// pivots (Hips/Chest/Head/LeftArm/…) when those parts exist, so
/// binding preserves the rest pose exactly.
pub const HUMANOID_BONES: &[(&str, Option<&str>, Vec3)] = &[
    ("root", None, Vec3::ZERO),
    ("pelvis", Some("root"), Vec3::new(0.0, 1.62, 0.0)),
    ("spine", Some("pelvis"), Vec3::new(0.0, 0.50, 0.0)),
    ("chest", Some("spine"), Vec3::new(0.0, 0.52, 0.0)),
    ("neck", Some("chest"), Vec3::new(0.0, 0.46, 0.0)),
    ("head", Some("neck"), Vec3::new(0.0, 0.30, 0.0)),
    ("left_arm", Some("chest"), Vec3::new(-0.74, 0.20, 0.0)),
    ("left_forearm", Some("left_arm"), Vec3::new(-0.31, -0.74, 0.0)),
    ("left_hand", Some("left_forearm"), Vec3::new(-0.08, -0.74, 0.05)),
    ("right_arm", Some("chest"), Vec3::new(0.74, 0.20, 0.0)),
    ("right_forearm", Some("right_arm"), Vec3::new(0.31, -0.74, 0.0)),
    ("right_hand", Some("right_forearm"), Vec3::new(0.08, -0.74, 0.05)),
    ("left_leg", Some("pelvis"), Vec3::new(-0.34, -0.04, 0.0)),
    ("left_shin", Some("left_leg"), Vec3::new(-0.06, -0.82, 0.10)),
    ("left_foot", Some("left_shin"), Vec3::new(-0.01, -0.62, 0.06)),
    ("right_leg", Some("pelvis"), Vec3::new(0.34, -0.04, 0.0)),
    ("right_shin", Some("right_leg"), Vec3::new(0.06, -0.82, 0.10)),
    ("right_foot", Some("right_shin"), Vec3::new(0.01, -0.62, 0.06)),
];

/// Conventional part -> bone rigid bindings for `rig_humanoid`.
/// Only parts that exist are bound. Forearm/shin/hand/foot parts are
/// deliberately not bound: in the part hierarchy they are flat
/// children of the arm/leg pivot, so detaching them would stop the
/// arm/leg part keys from carrying them. Their bones exist for the
/// IK (A5) and muscle (A9) steps.
pub const HUMANOID_BINDS: &[(&str, &str)] = &[
    ("Hips", "spine"),
    ("Chest", "chest"),
    ("Head", "head"),
    ("LeftArm", "left_arm"),
    ("RightArm", "right_arm"),
    ("LeftLeg", "left_leg"),
    ("RightLeg", "right_leg"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<String>,
    pub offset: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkinBinding {
    pub part: String,
    pub bone: String,
    pub weight: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rig {
    pub bones: Vec<Bone>,
    pub bindings: Vec<SkinBinding>,
}

impl Rig {
    pub fn add_bone(&mut self, name: &str, parent: Option<&str>, offset: Vec3) -> Result<(), String> {
        if name.is_empty() || name.contains(':') {
            return Err(format!("bone name '{name}' must be non-empty without ':'"));
        }
        if !(offset.x.is_finite() && offset.y.is_finite() && offset.z.is_finite()) {
            return Err(format!("bone '{name}' offset must be finite"));
        }
        if self.bones.iter().any(|b| b.name == name) {
            return Err(format!("duplicate bone '{name}'"));
        }
        if let Some(p) = parent {
            if !self.bones.iter().any(|b| b.name == p) {
                return Err(format!("bone '{name}' parent '{p}' must be declared first"));
            }
        }
        self.bones.push(Bone { name: name.into(), parent: parent.map(|p| p.into()), offset });
        Ok(())
    }
    pub fn bind(&mut self, part: &str, bone: &str, weight: f32) -> Result<(), String> {
        if !self.bones.iter().any(|b| b.name == bone) {
            return Err(format!("bind to unknown bone '{bone}'"));
        }
        if !(0.0..=1.0).contains(&weight) {
            return Err(format!("bind weight {weight} outside 0..=1"));
        }
        if self.bindings.iter().any(|b| b.part == part && b.bone == bone) {
            return Err(format!("duplicate bind '{part}' -> '{bone}'"));
        }
        self.bindings.push(SkinBinding { part: part.into(), bone: bone.into(), weight });
        Ok(())
    }
    pub fn has(&self, name: &str) -> bool { self.bones.iter().any(|b| b.name == name) }
    /// Standard humanoid hierarchy: the legacy capitalized bone
    /// names (grapes_hero2) or the A4 `rig_humanoid` lowercase set.
    pub fn is_humanoid(&self) -> bool {
        ["Root","Pelvis","Spine","Chest","Neck","Head",
         "LeftUpperArm","LeftForearm","LeftHand","RightUpperArm","RightForearm","RightHand",
         "LeftThigh","LeftShin","LeftFoot","RightThigh","RightShin","RightFoot"]
            .iter().all(|n| self.has(n))
            || HUMANOID_BONES.iter().all(|(n, _, _)| self.has(n))
    }
    /// Total skin weight per part (should be ~1.0 for smooth skinning).
    pub fn weight_of(&self, part: &str) -> f32 {
        self.bindings.iter().filter(|b| b.part == part).map(|b| b.weight).sum()
    }
}

/// Accumulated (position, rotation, scale) of a named node in hero
/// space, or None when the node does not exist.
fn world_transform(root: &Node, name: &str) -> Option<(Vec3, Quat, Vec3)> {
    fn walk(node: &Node, pos: Vec3, rot: Quat, scale: Vec3,
            name: &str) -> Option<(Vec3, Quat, Vec3)> {
        let world_pos = pos + rot.rotate(Vec3::new(
            scale.x * node.transform.position.x,
            scale.y * node.transform.position.y,
            scale.z * node.transform.position.z));
        let world_rot = rot * node.transform.rotation;
        let world_scale = Vec3::new(
            scale.x * node.transform.scale.x,
            scale.y * node.transform.scale.y,
            scale.z * node.transform.scale.z);
        if node.name == name {
            return Some((world_pos, world_rot, world_scale));
        }
        node.children.iter().find_map(|c| {
            walk(c, world_pos, world_rot, world_scale, name)
        })
    }
    // The hero root itself is the reference frame: its own placement
    // (place(x,z)) must not leak into part/bone rest transforms.
    if root.name == name {
        return Some((Vec3::ZERO, Quat::IDENTITY, Vec3::ONE));
    }
    root.children.iter().find_map(|c| {
        walk(c, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, name)
    })
}

fn detach(root: &mut Node, name: &str) -> Option<Node> {
    if let Some(i) = root.children.iter().position(|c| c.name == name) {
        return Some(root.children.remove(i));
    }
    root.children.iter_mut().find_map(|c| detach(c, name))
}

/// Rigidly bind a part under a bone (roadmap A4): the part node (and
/// its subtree) is reparented under the `bone:<bone>` node with its
/// rest world transform preserved, so the character looks identical
/// until a bone key poses the bone. Errors leave the tree untouched
/// where practical: unknown part/bone, binding the hero root, or a
/// cycle (part is an ancestor of the bone).
pub fn bind_part_to_bone(root: &mut Node, part: &str, bone: &str) -> Result<(), String> {
    let bone_node = bone_node_name(bone);
    if part == root.name {
        return Err(format!("cannot bind hero root '{part}' to bone '{bone}'"));
    }
    if part.starts_with("bone:") {
        return Err(format!("cannot bind bone node '{part}'"));
    }
    let (part_pos, part_rot, part_scale) = world_transform(root, part)
        .ok_or_else(|| format!("bind unknown part '{part}'"))?;
    let (bone_pos, bone_rot, bone_scale) = world_transform(root, &bone_node)
        .ok_or_else(|| format!("bind to unknown bone '{bone}'"))?;
    // Cycle check: the bone must not live inside the part subtree.
    if let Some(part_node) = root.find(part) {
        if part_node.find(&bone_node).is_some() {
            return Err(format!(
                "bind '{part}' -> '{bone}' would create a cycle"));
        }
    }
    // Already a direct child of the bone: nothing to move.
    if let Some(b) = root.find(&bone_node) {
        if b.children.iter().any(|c| c.name == part) {
            return Ok(());
        }
    }
    let mut node = detach(root, part)
        .ok_or_else(|| format!("bind unknown part '{part}'"))?;
    // Local transform that reproduces the part's world transform
    // under the bone: undo bone scale/rotation/translation.
    let inv_rot = Quat { x: -bone_rot.x, y: -bone_rot.y, z: -bone_rot.z,
                         w: bone_rot.w }.normalize();
    let delta = part_pos - bone_pos;
    node.transform.position = inv_rot.rotate(Vec3::new(
        delta.x / bone_scale.x, delta.y / bone_scale.y,
        delta.z / bone_scale.z));
    node.transform.rotation = inv_rot * part_rot;
    node.transform.scale = Vec3::new(
        part_scale.x / bone_scale.x, part_scale.y / bone_scale.y,
        part_scale.z / bone_scale.z);
    let parent = root.find_mut(&bone_node)
        .ok_or_else(|| format!("bind to unknown bone '{bone}'"))?;
    parent.children.push(node);
    Ok(())
}

/// Two-bone IK (law of cosines): returns (shoulder_angle, elbow_angle)
/// in radians for limb lengths l1/l2 reaching `distance` (clamped to
/// reachable range — stable, no NaN at full extension).
pub fn two_bone_ik(l1: f32, l2: f32, distance: f32) -> (f32, f32) {
    let d = distance.clamp((l1 - l2).abs() + 1e-4, l1 + l2 - 1e-4);
    let cos_elbow = ((l1*l1 + l2*l2 - d*d) / (2.0 * l1 * l2)).clamp(-1.0, 1.0);
    let elbow = std::f32::consts::PI - cos_elbow.acos();
    let cos_shoulder = ((l1*l1 + d*d - l2*l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    (cos_shoulder.acos(), elbow)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rig_hierarchy_and_bindings() {
        let mut rig = Rig::default();
        rig.add_bone("Root", None, Vec3::ZERO).unwrap();
        rig.add_bone("Pelvis", Some("Root"), Vec3::new(0.0, 0.9, 0.0)).unwrap();
        assert!(rig.add_bone("Head", Some("Neck"), Vec3::ZERO).is_err());
        rig.bind("Body", "Pelvis", 0.7).unwrap();
        rig.bind("Body", "Root", 0.3).unwrap();
        assert!((rig.weight_of("Body") - 1.0).abs() < 1e-4);
        assert!(rig.bind("X", "Nope", 1.0).is_err());
    }
    #[test]
    fn bind_reparents_preserving_world_and_bone_drives_part() {
        use crate::animation::world_position;
        // Hero -> Hips(0,1.6,0) -> LeftArm(-0.7,1.2,0) -> Fist(0,-1.4,0)
        // plus bone chain root -> pelvis(0,1.6,0) -> left_arm(-0.7,1.2,0).
        let fist = Node::new("Fist").at(Vec3::new(0.0, -1.4, 0.0));
        let arm = Node::new("LeftArm").at(Vec3::new(-0.7, 1.2, 0.0)).add(fist);
        let hips = Node::new("Hips").at(Vec3::new(0.0, 1.6, 0.0)).add(arm);
        let left_arm = Node::new(&bone_node_name("left_arm"))
            .at(Vec3::new(-0.7, 1.2, 0.0));
        let pelvis = Node::new(&bone_node_name("pelvis"))
            .at(Vec3::new(0.0, 1.6, 0.0)).add(left_arm);
        let root_bone = Node::new(&bone_node_name("root")).add(pelvis);
        let mut hero = Node::new("Hero").add(hips).add(root_bone);
        let before = world_position(&hero, "Fist").unwrap();
        bind_part_to_bone(&mut hero, "LeftArm", "left_arm").unwrap();
        let after = world_position(&hero, "Fist").unwrap();
        assert!((before - after).length() < 1e-5,
                "rest pose preserved: {before:?} vs {after:?}");
        // Rotating the bone now carries the bound part subtree.
        hero.find_mut(&bone_node_name("left_arm")).unwrap()
            .transform.rotation = Quat::from_euler(0.0, 0.0, 1.0);
        let posed = world_position(&hero, "Fist").unwrap();
        assert!((posed - after).length() > 0.5,
                "bone rotation moves fist: {after:?} -> {posed:?}");
        // Validation: unknown part/bone, cycle, root bind.
        assert!(bind_part_to_bone(&mut hero, "Nope", "left_arm").is_err());
        assert!(bind_part_to_bone(&mut hero, "Fist", "nope").is_err());
        assert!(bind_part_to_bone(&mut hero, "Hero", "left_arm").is_err());
        let mut rig = Rig::default();
        rig.add_bone("root", None, Vec3::ZERO).unwrap();
        assert!(rig.bind("Fist", "root", 1.5).is_err());
        rig.bind("Fist", "root", 1.0).unwrap();
        assert!(rig.bind("Fist", "root", 0.5).is_err(), "duplicate bind");
        assert!(rig.add_bone("bad:name", None, Vec3::ZERO).is_err());
    }
    #[test]
    fn ik_pose_reaches_target() {
        for (reach, dir) in [(1.2, 0.0), (1.4, 0.35), (0.9, -0.2), (1.79, 0.1)] {
            let (u, l) = ik_pose(1.0, 0.85, reach, dir);
            let end = limb_fk(1.0, 0.85, u, l);
            let target = Vec3::new(0.0, -reach * dir.cos(), reach * dir.sin());
            assert!((end - target).length() < 0.02, "reach {reach} dir {dir}: {end:?} vs {target:?}");
        }
    }
    #[test]
    fn two_bone_ik_stable() {
        let (s, e) = two_bone_ik(1.0, 1.0, 1.414);
        assert!((e - std::f32::consts::FRAC_PI_2).abs() < 0.01, "{s} {e}");
        for d in [0.0, 0.5, 2.0, 10.0] {
            let (s, e) = two_bone_ik(1.0, 0.8, d);
            assert!(s.is_finite() && e.is_finite());
        }
    }
}

/// Forward kinematics for a two-bone limb in the sagittal plane.
/// Rotation-x convention matches scene nodes: positive rot.x swings
/// the limb backward (-z), negative forward (+z); limb points -y at rest.
pub fn limb_fk(l1: f32, l2: f32, upper_rx: f32, lower_rx: f32) -> Vec3 {
    let seg = |len: f32, rx: f32| Vec3::new(0.0, -len * rx.cos(), -len * rx.sin());
    seg(l1, upper_rx) + seg(l2, upper_rx + lower_rx)
}

/// IK pose (upper_rx, lower_rx) reaching `reach` at `direction`
/// radians from straight-down toward forward (+z), knee/elbow
/// bending backward. End effector lands on the target (see tests).
pub fn ik_pose(l1: f32, l2: f32, reach: f32, direction: f32) -> (f32, f32) {
    let (shoulder, elbow) = two_bone_ik(l1, l2, reach);
    (-(direction + shoulder), elbow)
}
