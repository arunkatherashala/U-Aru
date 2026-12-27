//! Commands and the undo/redo history.
//!
//! [`Command::apply`] changes the project and returns the exact inverse. A
//! command that fails leaves the project untouched, also inside a batch.

use crate::{
    animation, AssetId, CoreError, Material, MeshAsset, Node, NodeId, NodeKind, Project, RenderSettings, Result,
    Transform,
};
use killer_core::audio::Audio;
use killer_core::skeleton::Rig;
use killer_core::timeline::{check_clip, check_effect, check_keys, Clip, Cut, Effect, Key, Shot, TrackId};
use killer_core::world::WorldDef;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A node with everything below it, as held by insert and by undo of remove.
#[derive(Clone, Debug, PartialEq)]
pub struct Subtree {
    pub root: NodeId,
    pub nodes: Vec<(NodeId, Node)>,
}

impl Subtree {
    pub fn single(id: NodeId, node: Node) -> Self {
        Subtree { root: id, nodes: vec![(id, node)] }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Swaps the whole project, for edits made in its Killer script.
    Replace(Box<Project>),
    SetProjectName(String),
    SetSettings(RenderSettings),
    SetTransform {
        node: NodeId,
        to: Transform,
    },
    SetName {
        node: NodeId,
        to: String,
    },
    SetVisible {
        node: NodeId,
        to: bool,
    },
    SetKind {
        node: NodeId,
        to: NodeKind,
    },
    Insert {
        parent: Option<NodeId>,
        index: usize,
        tree: Subtree,
    },
    Remove {
        node: NodeId,
    },
    /// Moves a node; its local transform is kept.
    Reparent {
        node: NodeId,
        parent: Option<NodeId>,
        index: usize,
    },
    /// `None` removes the asset (refused while a node uses it).
    PutMesh {
        id: AssetId,
        to: Option<Arc<MeshAsset>>,
    },
    PutMaterial {
        id: AssetId,
        to: Option<Material>,
    },
    /// `None` removes the clip (refused while a shot plays it).
    PutClip {
        name: String,
        to: Option<Box<Clip>>,
    },
    SetClipSeconds {
        clip: String,
        to: f32,
    },
    /// All keys of one track; `None` removes the track.
    PutKeys {
        clip: String,
        track: TrackId,
        to: Option<Vec<Key>>,
    },
    /// `None` removes the shot (refused while the movie shows it).
    PutShot {
        name: String,
        to: Option<Box<Shot>>,
    },
    /// The movie: which shots, in which order.
    SetCuts(Vec<Cut>),
    SetEffects(Vec<Effect>),
    /// All sound of the film.
    SetAudio(Box<Audio>),
    /// `None` removes the rig; its nodes stay.
    PutRig {
        name: String,
        to: Option<Arc<Rig>>,
    },
    /// A particle recipe of this film; `None` removes it.
    PutRecipe {
        name: String,
        to: Option<Vec<killer_core::particles::Layer>>,
    },
    /// Terrain, sky, props, weather, bodies and simulations.
    SetWorld(Box<WorldDef>),
    Batch(Vec<Command>),
}

impl Command {
    /// Applies the command and returns the command that undoes it.
    pub fn apply(self, p: &mut Project) -> Result<Command> {
        Ok(match self {
            Command::Replace(mut to) => {
                std::mem::swap(p, &mut to);
                Command::Replace(to)
            }
            Command::SetProjectName(to) => Command::SetProjectName(std::mem::replace(&mut p.name, to)),
            Command::SetSettings(to) => {
                to.validate()?;
                Command::SetSettings(std::mem::replace(&mut p.settings, to))
            }
            Command::SetTransform { node, to } => {
                if !to.is_finite() {
                    return Err(CoreError::Invalid("transform holds a non-finite number".into()));
                }
                let n = p.scene.node_mut(node)?;
                Command::SetTransform { node, to: std::mem::replace(&mut n.transform, to) }
            }
            Command::SetName { node, to } => {
                Command::SetName { node, to: std::mem::replace(&mut p.scene.node_mut(node)?.name, to) }
            }
            Command::SetVisible { node, to } => {
                Command::SetVisible { node, to: std::mem::replace(&mut p.scene.node_mut(node)?.visible, to) }
            }
            Command::SetKind { node, to } => {
                p.check_kind(&to)?;
                let old = std::mem::replace(&mut p.scene.node_mut(node)?.kind, to);
                if animation::node_type(&old) != animation::node_type(&to) {
                    if let Err(e) = p.check_timeline_links().and_then(|()| p.check_world(&p.world)) {
                        p.scene.node_mut(node)?.kind = old;
                        return Err(e);
                    }
                }
                if let Err(e) = p.check_rig_links() {
                    p.scene.node_mut(node)?.kind = old;
                    return Err(e);
                }
                Command::SetKind { node, to: old }
            }
            Command::Insert { parent, index, tree } => insert(p, parent, index, tree)?,
            Command::Remove { node } => remove(p, node)?,
            Command::Reparent { node, parent, index } => {
                let back = reparent(p, node, parent, index)?;
                if let (Err(e), Command::Reparent { node, parent, index }) = (p.check_rig_links(), &back) {
                    reparent(p, *node, *parent, *index)?;
                    return Err(e);
                }
                back
            }
            Command::PutMesh { id, to } => {
                if to.is_none() && p.is_asset_used(id) {
                    return Err(CoreError::AssetInUse(id));
                }
                if p.materials.contains_key(&id) {
                    return Err(CoreError::Invalid(format!("asset id {} is a material", id.0)));
                }
                if let Some(m) = &to {
                    m.data.validate()?;
                }
                let old = match to {
                    Some(m) => p.meshes.insert(id, m),
                    None => p.meshes.remove(&id),
                };
                if let Err(e) = p.check_rig_links() {
                    match old {
                        Some(m) => p.meshes.insert(id, m),
                        None => p.meshes.remove(&id),
                    };
                    return Err(e);
                }
                Command::PutMesh { id, to: old }
            }
            Command::PutMaterial { id, to } => {
                if to.is_none() && p.is_asset_used(id) {
                    return Err(CoreError::AssetInUse(id));
                }
                if p.meshes.contains_key(&id) {
                    return Err(CoreError::Invalid(format!("asset id {} is a mesh", id.0)));
                }
                if to.as_ref().is_some_and(|m| !m.is_finite()) {
                    return Err(CoreError::Invalid("material holds a non-finite number".into()));
                }
                let removed = to.is_none();
                let old = match to {
                    Some(m) => p.materials.insert(id, m),
                    None => p.materials.remove(&id),
                };
                if let (true, Some(m)) = (removed, &old) {
                    if let Err(e) = p.check_timeline_links() {
                        p.materials.insert(id, m.clone());
                        return Err(e);
                    }
                }
                Command::PutMaterial { id, to: old }
            }
            Command::PutClip { name, to } => {
                if let Some(c) = &to {
                    check_clip(c).map_err(CoreError::Invalid)?;
                    c.tracks.keys().try_for_each(|id| p.check_track(id))?;
                } else if p.timeline.shots.values().flat_map(|s| &s.plays).any(|play| play.clip == name) {
                    return Err(CoreError::Invalid(format!("clip {name:?} is still played by a shot")));
                } else if p.world.simulations.iter().any(|(n, s)| *n == name || s.follow.as_ref() == Some(&name)) {
                    return Err(CoreError::Invalid(format!("clip {name:?} is still used by a simulation")));
                }
                let clips = &mut Arc::make_mut(&mut p.timeline).clips;
                let old = match to {
                    Some(c) => clips.insert(name.clone(), *c),
                    None => clips.remove(&name),
                };
                Command::PutClip { name, to: old.map(Box::new) }
            }
            Command::SetClipSeconds { clip, to } => {
                if !(to.is_finite() && to > 0.0) {
                    return Err(CoreError::Invalid("a clip must be longer than 0 s".into()));
                }
                let old = std::mem::replace(&mut clip_mut(p, &clip)?.seconds, to);
                Command::SetClipSeconds { clip, to: old }
            }
            Command::PutKeys { clip, track, to } => {
                if let Some(keys) = &to {
                    check_keys(track.property, keys).map_err(CoreError::Invalid)?;
                    p.check_track(&track)?;
                }
                let tracks = &mut clip_mut(p, &clip)?.tracks;
                let old = match to {
                    Some(k) => tracks.insert(track, k),
                    None => tracks.remove(&track),
                };
                Command::PutKeys { clip, track, to: old }
            }
            Command::PutShot { name, to } => {
                let swap = |p: &mut Project, to: Option<Box<Shot>>| {
                    let shots = &mut Arc::make_mut(&mut p.timeline).shots;
                    match to {
                        Some(s) => shots.insert(name.clone(), *s),
                        None => shots.remove(&name),
                    }
                    .map(Box::new)
                };
                let old = swap(p, to);
                if let Err(e) = check_shots(p) {
                    swap(p, old);
                    return Err(e);
                }
                Command::PutShot { name, to: old }
            }
            Command::SetCuts(to) => {
                let old = std::mem::replace(&mut Arc::make_mut(&mut p.timeline).cuts, to);
                if let Err(e) = check_shots(p) {
                    Arc::make_mut(&mut p.timeline).cuts = old;
                    return Err(e);
                }
                Command::SetCuts(old)
            }
            Command::SetEffects(to) => {
                to.iter().try_for_each(check_effect).map_err(CoreError::Invalid)?;
                let old = std::mem::replace(&mut Arc::make_mut(&mut p.timeline).effects, to);
                if let Err(e) = p.check_shot_links() {
                    Arc::make_mut(&mut p.timeline).effects = old;
                    return Err(e);
                }
                Command::SetEffects(old)
            }
            Command::SetAudio(to) => {
                to.check().map_err(CoreError::Invalid)?;
                let old = std::mem::replace(&mut Arc::make_mut(&mut p.timeline).audio, *to);
                if let Err(e) = check_shots(p) {
                    Arc::make_mut(&mut p.timeline).audio = old;
                    return Err(e);
                }
                Command::SetAudio(Box::new(old))
            }
            Command::PutRig { name, to } => {
                let old = crate::rig::put(p, &name, to)?;
                Command::PutRig { name, to: old }
            }
            Command::PutRecipe { name, to } => {
                if let Some(layers) = &to {
                    killer_core::timeline::check_recipe(layers).map_err(CoreError::Invalid)?;
                }
                let recipes = &mut Arc::make_mut(&mut p.timeline).recipes;
                let old = match to {
                    Some(layers) => recipes.insert(name.clone(), layers),
                    None => recipes.remove(&name),
                };
                Command::PutRecipe { name, to: old }
            }
            Command::SetWorld(to) => {
                p.check_world(&to)?;
                let old = std::mem::replace(&mut p.world, Arc::new(*to));
                Command::SetWorld(Box::new(Arc::unwrap_or_clone(old)))
            }
            Command::Batch(cmds) => {
                let mut inverse = Vec::with_capacity(cmds.len());
                for c in cmds {
                    match c.apply(p) {
                        Ok(i) => inverse.push(i),
                        Err(e) => {
                            for i in inverse.into_iter().rev() {
                                i.apply(p).expect("inverse of an applied command applies");
                            }
                            return Err(e);
                        }
                    }
                }
                inverse.reverse();
                Command::Batch(inverse)
            }
        })
    }

    /// True when both commands overwrite exactly the same properties, so that
    /// the older inverse alone undoes both.
    fn same_target(&self, other: &Command) -> bool {
        use Command::*;
        match (self, other) {
            (Replace(_), Replace(_)) | (SetProjectName(_), SetProjectName(_)) | (SetSettings(_), SetSettings(_)) => {
                true
            }
            (SetTransform { node: a, .. }, SetTransform { node: b, .. })
            | (SetName { node: a, .. }, SetName { node: b, .. })
            | (SetVisible { node: a, .. }, SetVisible { node: b, .. })
            | (SetKind { node: a, .. }, SetKind { node: b, .. }) => a == b,
            (PutMesh { id: a, .. }, PutMesh { id: b, .. }) | (PutMaterial { id: a, .. }, PutMaterial { id: b, .. }) => {
                a == b
            }
            (PutClip { name: a, .. }, PutClip { name: b, .. })
            | (PutShot { name: a, .. }, PutShot { name: b, .. })
            | (PutRig { name: a, .. }, PutRig { name: b, .. })
            | (SetClipSeconds { clip: a, .. }, SetClipSeconds { clip: b, .. }) => a == b,
            (PutKeys { clip: a, track: s, .. }, PutKeys { clip: b, track: t, .. }) => a == b && s == t,
            (PutRecipe { name: a, .. }, PutRecipe { name: b, .. }) => a == b,
            (SetCuts(_), SetCuts(_))
            | (SetEffects(_), SetEffects(_))
            | (SetAudio(_), SetAudio(_))
            | (SetWorld(_), SetWorld(_)) => true,
            (Batch(a), Batch(b)) => {
                // An inverse batch is reversed, so compare as sets.
                a.len() == b.len() && a.iter().all(|x| b.iter().any(|y| x.same_target(y)))
            }
            _ => false,
        }
    }
}

fn clip_mut<'a>(p: &'a mut Project, name: &str) -> Result<&'a mut Clip> {
    if !p.timeline.clips.contains_key(name) {
        return Err(CoreError::Invalid(format!("clip {name:?} does not exist")));
    }
    Ok(Arc::make_mut(&mut p.timeline).clips.get_mut(name).expect("checked above"))
}

fn check_shots(p: &Project) -> Result<()> {
    p.timeline.check_shots().map_err(CoreError::Invalid)?;
    p.check_shot_links()
}

fn insert(p: &mut Project, parent: Option<NodeId>, index: usize, tree: Subtree) -> Result<Command> {
    if index > p.scene.siblings(parent)?.len() {
        return Err(CoreError::Invalid("insert position out of range".into()));
    }
    let mut own = BTreeMap::new();
    for (id, n) in &tree.nodes {
        if p.scene.contains(*id) || own.insert(*id, n.clone()).is_some() {
            return Err(CoreError::DuplicateNode(*id));
        }
        p.check_kind(&n.kind)?;
    }
    let root = own.get_mut(&tree.root).ok_or(CoreError::MissingNode(tree.root))?;
    root.parent = None;
    let mut own = crate::Scene::from_parts(own, vec![tree.root])?.nodes;
    own.get_mut(&tree.root).expect("root was checked").parent = parent;
    p.scene.nodes.append(&mut own);
    p.scene.siblings_mut(parent)?.insert(index, tree.root);
    Ok(Command::Remove { node: tree.root })
}

fn remove(p: &mut Project, node: NodeId) -> Result<Command> {
    let parent = p.scene.node(node)?.parent;
    let index = position(p, parent, node)?;
    let ids = p.scene.descendants(node);
    if !animation::forget_nodes(p, &ids).is_empty() {
        return Err(CoreError::Invalid("the timeline, a rig or a body still uses this node".into()));
    }
    p.scene.siblings_mut(parent)?.remove(index);
    let nodes = ids.into_iter().filter_map(|id| p.scene.nodes.remove(&id).map(|n| (id, n))).collect();
    Ok(Command::Insert { parent, index, tree: Subtree { root: node, nodes } })
}

fn reparent(p: &mut Project, node: NodeId, parent: Option<NodeId>, index: usize) -> Result<Command> {
    let old_parent = p.scene.node(node)?.parent;
    if let Some(np) = parent {
        p.scene.node(np)?;
        if p.scene.is_under(np, node) {
            return Err(CoreError::Cycle(node));
        }
    }
    let old_index = position(p, old_parent, node)?;
    // `index` counts positions after the node was taken out.
    let room = p.scene.siblings(parent)?.len() - usize::from(parent == old_parent);
    if index > room {
        return Err(CoreError::Invalid("move position out of range".into()));
    }
    p.scene.siblings_mut(old_parent)?.remove(old_index);
    p.scene.siblings_mut(parent)?.insert(index, node);
    p.scene.node_mut(node)?.parent = parent;
    Ok(Command::Reparent { node, parent: old_parent, index: old_index })
}

fn position(p: &Project, parent: Option<NodeId>, node: NodeId) -> Result<usize> {
    p.scene.siblings(parent)?.iter().position(|c| *c == node).ok_or(CoreError::MissingNode(node))
}

struct Entry {
    label: String,
    /// Undoes the step while on the undo stack, redoes it on the redo stack.
    command: Command,
    merge_key: Option<u64>,
    /// State ids on both sides of the step.
    before: u64,
    after: u64,
}

/// Undo/redo stack. Every edit goes through [`History::run`].
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    limit: usize,
    state: u64,
    next_state: u64,
    saved: u64,
}

impl Default for History {
    fn default() -> Self {
        History::with_limit(1000)
    }
}

impl History {
    pub fn with_limit(limit: usize) -> Self {
        History { undo: Vec::new(), redo: Vec::new(), limit: limit.max(1), state: 0, next_state: 1, saved: 0 }
    }

    pub fn run(&mut self, p: &mut Project, label: impl Into<String>, cmd: Command) -> Result<()> {
        self.push(p, label.into(), cmd, None)
    }

    /// Like `run`, but joins the previous step when both carry the same key and
    /// touch the same properties. One gizmo or slider drag = one undo step.
    pub fn run_merged(&mut self, p: &mut Project, label: impl Into<String>, cmd: Command, key: u64) -> Result<()> {
        self.push(p, label.into(), cmd, Some(key))
    }

    fn push(&mut self, p: &mut Project, label: String, cmd: Command, merge_key: Option<u64>) -> Result<()> {
        let command = cmd.apply(p)?;
        self.redo.clear();
        let before = self.state;
        self.state = self.next_state;
        self.next_state += 1;
        if let Some(last) = self.undo.last_mut() {
            if merge_key.is_some() && last.merge_key == merge_key && last.command.same_target(&command) {
                last.after = self.state;
                return Ok(());
            }
        }
        self.undo.push(Entry { label, command, merge_key, before, after: self.state });
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        Ok(())
    }

    /// Ends the current drag: later edits start a new step.
    pub fn seal(&mut self) {
        if let Some(e) = self.undo.last_mut() {
            e.merge_key = None;
        }
    }

    /// Returns the label of the undone step.
    pub fn undo(&mut self, p: &mut Project) -> Option<String> {
        let e = self.undo.pop()?;
        let label = e.label.clone();
        let command = e.command.apply(p).expect("history matches the project");
        self.state = e.before;
        self.redo.push(Entry { command, merge_key: None, ..e });
        Some(label)
    }

    pub fn redo(&mut self, p: &mut Project) -> Option<String> {
        let e = self.redo.pop()?;
        let label = e.label.clone();
        let command = e.command.apply(p).expect("history matches the project");
        self.state = e.after;
        self.undo.push(Entry { command, ..e });
        Some(label)
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|e| e.label.as_str())
    }
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Identifies the current content; changes with every edit, undo and redo.
    pub fn state_id(&self) -> u64 {
        self.state
    }
    pub fn mark_saved(&mut self) {
        self.saved = self.state;
    }
    /// Marks the content as not saved anywhere (recovered or freshly imported).
    pub fn mark_unsaved(&mut self) {
        self.saved = u64::MAX;
    }
    pub fn is_dirty(&self) -> bool {
        self.state != self.saved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::sample_project;
    use crate::testkit::{random_command, Rng};
    use glam::Vec3;

    fn moved(node: u64, x: f32) -> Command {
        Command::SetTransform { node: NodeId(node), to: Transform::at(Vec3::new(x, 0.0, 0.0)) }
    }

    #[test]
    fn random_edits_undo_and_redo_exactly() {
        for seed in 0..100 {
            let mut rng = Rng::new(seed);
            let start = sample_project("t");
            let (mut p, mut h) = (start.clone(), History::default());
            for _ in 0..60 {
                let c = random_command(&p, &mut rng);
                let before = p.clone();
                if h.run(&mut p, "edit", c).is_err() {
                    assert_eq!(p, before, "a failed command must not change anything");
                }
                p.scene().validate().unwrap();
            }
            let end = p.clone();
            while h.undo(&mut p).is_some() {}
            assert_eq!(p, start, "seed {seed}");
            assert!(!h.is_dirty());
            while h.redo(&mut p).is_some() {}
            assert_eq!(p, end, "seed {seed}");
        }
    }

    #[test]
    fn one_drag_is_one_step() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        for i in 0..50 {
            let c = Command::Batch(vec![moved(1, i as f32), moved(2, -i as f32)]);
            h.run_merged(&mut p, "Move", c, 7).unwrap();
        }
        assert_eq!(h.undo_len(), 1);
        h.seal();
        h.run_merged(&mut p, "Move", moved(1, 9.0), 7).unwrap();
        assert_eq!(h.undo_len(), 2);
        h.undo(&mut p);
        h.undo(&mut p);
        assert_eq!(p, start);
    }

    #[test]
    fn same_key_on_another_target_is_not_joined() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run_merged(&mut p, "a", moved(1, 5.0), 1).unwrap();
        h.run_merged(&mut p, "b", moved(2, 5.0), 1).unwrap();
        assert_eq!(h.undo_len(), 2);
        while h.undo(&mut p).is_some() {}
        assert_eq!(p, start);
    }

    #[test]
    fn failed_batch_rolls_back() {
        let start = sample_project("t");
        let mut p = start.clone();
        let c = Command::Batch(vec![moved(1, 5.0), Command::Remove { node: NodeId(2) }, moved(99, 1.0)]);
        assert_eq!(c.apply(&mut p), Err(CoreError::MissingNode(NodeId(99))));
        assert_eq!(p, start);
    }

    #[test]
    fn illegal_edits_are_refused() {
        let mut p = sample_project("t");
        Command::Reparent { node: NodeId(2), parent: Some(NodeId(1)), index: 0 }.apply(&mut p).unwrap();
        let cycle = Command::Reparent { node: NodeId(1), parent: Some(NodeId(2)), index: 0 };
        assert_eq!(cycle.apply(&mut p), Err(CoreError::Cycle(NodeId(1))));
        let used = Command::PutMesh { id: AssetId(1), to: None };
        assert_eq!(used.apply(&mut p), Err(CoreError::AssetInUse(AssetId(1))));
        assert!(moved(1, f32::NAN).apply(&mut p).is_err());
    }

    #[test]
    fn dirty_follows_the_saved_state() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        h.run(&mut p, "a", moved(1, 1.0)).unwrap();
        h.mark_saved();
        assert!(!h.is_dirty());
        h.undo(&mut p);
        assert!(h.is_dirty());
        h.redo(&mut p);
        assert!(!h.is_dirty());
        h.undo(&mut p);
        h.run(&mut p, "b", moved(1, 2.0)).unwrap();
        assert!(h.is_dirty(), "a new branch is not the saved state");
    }
}
