//! Rigs in a project: links to the scene, edits and clean-up.
//!
//! The maths (IK, skinning, cycles) is in the crate `studio-rig`.

use crate::{Command, CoreError, NodeId, NodeKind, Project, Result};
use killer_core::skeleton::{Influence, Rig, Weights};
use std::collections::BTreeMap;
use std::sync::Arc;

/// By name.
pub type Rigs = BTreeMap<String, Arc<Rig>>;

impl Project {
    pub fn rigs(&self) -> &Rigs {
        &self.rigs
    }

    /// The project with these rigs; every link is checked.
    pub fn with_rigs(mut self, rigs: Rigs) -> Result<Project> {
        for (name, r) in &rigs {
            r.check().map_err(|e| CoreError::Invalid(format!("rig {name:?}: {e}")))?;
        }
        self.rigs = rigs;
        self.check_rig_links()?;
        Ok(self)
    }

    /// Everything the rigs name is in the scene and fits. Cheap: it does not
    /// look at single weights.
    pub(crate) fn check_rig_links(&self) -> Result<()> {
        self.rigs
            .iter()
            .try_for_each(|(name, r)| self.check_links(r).map_err(|e| CoreError::Invalid(format!("rig {name:?}: {e}"))))
    }

    fn check_links(&self, r: &Rig) -> Result<()> {
        r.nodes().try_for_each(|n| self.scene.node(NodeId(n)).map(drop))?;
        for b in &r.bones {
            let above = b.parent.map_or(r.root, |p| r.bones[p].node);
            if !self.scene.is_under(NodeId(b.node), NodeId(above)) {
                return Err(CoreError::Invalid(format!("bone {:?} must stay below the bone above it", b.name)));
            }
        }
        for (node, s) in &r.skins {
            let NodeKind::Mesh { mesh, .. } = self.scene.node(NodeId(*node))?.kind else {
                return Err(CoreError::Invalid(format!("node {node} has weights, so it must have a mesh")));
            };
            let have = self.meshes.get(&mesh).ok_or(CoreError::MissingAsset(mesh))?.data.positions.len();
            if let Weights::Stored(w) = &s.weights {
                if w.len() != have {
                    let text = format!("node {node} has {} weights for {have} vertices", w.len());
                    return Err(CoreError::Invalid(text));
                }
            }
        }
        Ok(())
    }
}

/// Puts, replaces or (with `None`) removes a rig. Gives back the old one.
pub(crate) fn put(p: &mut Project, name: &str, to: Option<Arc<Rig>>) -> Result<Option<Arc<Rig>>> {
    let swap = |p: &mut Project, to: Option<Arc<Rig>>| match to {
        Some(r) => p.rigs.insert(name.into(), r),
        None => p.rigs.remove(name),
    };
    if let Some(r) = &to {
        r.check()
            .and_then(|()| p.check_links(r).map_err(|e| e.to_string()))
            .map_err(|e| CoreError::Invalid(format!("rig {name:?}: {e}")))?;
    }
    Ok(swap(p, to))
}

/// Commands that remove everything in the rigs that names one of `gone`.
pub(crate) fn forget(p: &Project, gone: impl Fn(u64) -> bool) -> Vec<Command> {
    p.rigs
        .iter()
        .filter(|(_, r)| r.nodes().any(&gone))
        .map(|(name, r)| Command::PutRig { name: name.clone(), to: without(r, &gone).map(Arc::new) })
        .collect()
}

/// The rig without some nodes. Vertices of a lost bone follow the bone above it.
/// `None` when nothing useful is left.
fn without(r: &Rig, gone: &dyn Fn(u64) -> bool) -> Option<Rig> {
    if gone(r.root) {
        return None;
    }
    // New index of every bone that stays.
    let mut keep: Vec<Option<usize>> = Vec::new();
    let mut out = Rig { root: r.root, ..Rig::default() };
    for b in &r.bones {
        let stays = !gone(b.node) && b.parent.is_none_or(|p| keep[p].is_some());
        keep.push(stays.then_some(out.bones.len()));
        if stays {
            let mut b = b.clone();
            b.parent = b.parent.and_then(|p| keep[p]);
            out.bones.push(b);
        }
    }
    if out.bones.is_empty() {
        return None;
    }
    for k in r.iks.iter().filter(|k| !gone(k.target)) {
        if let Some(bone) = keep[k.bone] {
            out.iks.push(killer_core::skeleton::Ik { bone, pole: k.pole.filter(|p| !gone(*p)), ..k.clone() });
        }
    }
    let home = |mut bone: usize| loop {
        match (keep[bone], r.bones[bone].parent) {
            (Some(new), _) => return new as u16,
            (None, Some(p)) => bone = p,
            (None, None) => return 0,
        }
    };
    for (node, s) in r.skins.iter().filter(|(n, _)| !gone(**n)) {
        let mut s = s.clone();
        if let Weights::Stored(all) = &mut s.weights {
            if keep.iter().any(Option::is_none) {
                for v in all {
                    let moved = v.bones.iter().zip(&v.weights).filter(|(_, w)| **w > 0.0);
                    *v = Influence::from_any(moved.map(|(b, w)| (home(usize::from(*b)), *w)), 0);
                }
            }
        }
        out.skins.insert(*node, s);
    }
    out.poses = r.poses.clone();
    for pose in out.poses.values_mut() {
        pose.retain(|bone, _| out.bones.iter().any(|b| b.name == *bone));
    }
    Some(out)
}
