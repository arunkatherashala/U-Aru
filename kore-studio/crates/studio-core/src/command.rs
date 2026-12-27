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

/// A transaction builder for atomic command groups.
///
/// Transactions ensure that multiple commands either all apply or none apply.
/// The batch is not added to history until `commit()` is called.
pub struct Transaction {
    commands: Vec<Command>,
    label: String,
}

impl Transaction {
    /// Creates a new transaction with a label.
    pub fn new(label: impl Into<String>) -> Self {
        Transaction { commands: Vec::new(), label: label.into() }
    }

    /// Adds a command to this transaction.
    pub fn push(&mut self, cmd: Command) -> &mut Self {
        self.commands.push(cmd);
        self
    }

    /// Adds multiple commands to this transaction.
    pub fn extend(&mut self, cmds: impl IntoIterator<Item = Command>) -> &mut Self {
        self.commands.extend(cmds);
        self
    }

    /// Returns the number of commands in this transaction.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// True if this transaction contains no commands.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Converts this transaction into a batch command.
    pub fn into_command(self) -> Command {
        Command::Batch(self.commands)
    }

    /// Applies the transaction to a project and returns the inverse.
    pub fn apply(self, p: &mut Project) -> Result<Transaction> {
        let inverse = self.into_command().apply(p)?;
        if let Command::Batch(cmds) = inverse {
            Ok(Transaction { commands: cmds, label: self.label })
        } else {
            unreachable!("batch command returns batch inverse")
        }
    }
}

impl From<Transaction> for Command {
    fn from(tx: Transaction) -> Self {
        Command::Batch(tx.commands)
    }
}

/// Undo/redo stack. Every edit goes through [`History::run`].
///
/// # Branching
///
/// When [`History::run`] is called after one or more [`History::redo`] calls,
/// the redo stack is cleared and a new branch is created. This prevents
/// "lost" redo history and matches user expectations from most editors.
///
/// # Memory Efficiency
///
/// The history is bounded by a configurable limit (default 1000 operations).
/// When the limit is exceeded, the oldest entries are discarded.
/// Commands are stored efficiently using references to shared data (Arc).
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

    pub fn redo_len(&self) -> usize {
        self.redo.len()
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

    /// Clears all undo/redo history and resets to initial state.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.state = 0;
        self.next_state = 1;
        self.saved = 0;
    }

    /// Returns true if undo is available.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Returns true if redo is available.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Undoes and redoes to verify the command is invertible.
    /// Used for validation; does not modify the history.
    fn verify_round_trip(cmd: &Command, p: &mut Project) -> Result<()> {
        let inverse = cmd.clone().apply(p)?;
        inverse.apply(p)?;
        Ok(())
    }

    /// Returns the total memory used (approximate, in bytes).
    pub fn memory_usage(&self) -> usize {
        (self.undo.len() + self.redo.len()) * std::mem::size_of::<Entry>()
            + self.undo.iter().map(|e| std::mem::size_of_val(&e.label) + e.label.len()).sum::<usize>()
            + self.redo.iter().map(|e| std::mem::size_of_val(&e.label) + e.label.len()).sum::<usize>()
    }

    /// Creates a new transaction for atomic command grouping.
    pub fn transaction(&self, label: impl Into<String>) -> Transaction {
        Transaction::new(label)
    }

    /// Applies a transaction to the project and adds it to history.
    pub fn run_transaction(&mut self, p: &mut Project, mut tx: Transaction) -> Result<()> {
        if tx.is_empty() {
            return Ok(());
        }
        self.run(p, tx.label.clone(), tx.into_command())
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

    // ==================== Basic Undo/Redo Tests ====================

    #[test]
    fn single_undo_redo() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run(&mut p, "move", moved(1, 5.0)).unwrap();
        assert_ne!(p, start);
        h.undo(&mut p);
        assert_eq!(p, start);
        h.redo(&mut p);
        assert_ne!(p, start);
    }

    #[test]
    fn multiple_undo_redo_sequence() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        for i in 0..10 {
            h.run(&mut p, format!("move {i}"), moved(1, i as f32)).unwrap();
        }
        assert_eq!(h.undo_len(), 10);
        for _ in 0..10 {
            h.undo(&mut p);
        }
        assert_eq!(p, start);
        for _ in 0..10 {
            h.redo(&mut p);
        }
        assert_ne!(p, start);
    }

    #[test]
    fn undo_at_root_does_nothing() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        assert!(h.undo(&mut p).is_none());
        assert_eq!(h.undo_len(), 0);
    }

    #[test]
    fn redo_at_tip_does_nothing() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        h.run(&mut p, "move", moved(1, 1.0)).unwrap();
        h.undo(&mut p);
        h.redo(&mut p);
        assert!(h.redo(&mut p).is_none());
        assert_eq!(h.redo_len(), 0);
    }

    // ==================== Branching Tests ====================

    #[test]
    fn new_command_after_redo_clears_redo_stack() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run(&mut p, "a", moved(1, 1.0)).unwrap();
        h.run(&mut p, "b", moved(1, 2.0)).unwrap();
        h.undo(&mut p);
        h.undo(&mut p);
        assert_eq!(h.redo_len(), 2);
        h.redo(&mut p);
        h.run(&mut p, "c", moved(1, 3.0)).unwrap();
        assert_eq!(h.redo_len(), 0, "redo stack cleared on new command");
    }

    #[test]
    fn branching_creates_new_history_path() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run(&mut p, "a", moved(1, 1.0)).unwrap();
        h.run(&mut p, "b", moved(1, 2.0)).unwrap();
        let with_ab = p.clone();
        h.undo(&mut p);
        h.undo(&mut p);
        h.redo(&mut p);
        h.run(&mut p, "c", moved(1, 3.0)).unwrap();
        let with_ac = p.clone();
        assert_ne!(with_ab, with_ac, "branching creates different state");
        h.undo(&mut p);
        assert_eq!(p, start);
    }

    #[test]
    fn multiple_undo_redo_exactly() {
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

    // ==================== Merging Tests ====================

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
    fn seal_prevents_merging() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run_merged(&mut p, "a", moved(1, 1.0), 1).unwrap();
        h.seal();
        h.run_merged(&mut p, "b", moved(1, 2.0), 1).unwrap();
        assert_eq!(h.undo_len(), 2);
        h.undo(&mut p);
        h.undo(&mut p);
        assert_eq!(p, start);
    }

    #[test]
    fn merge_key_zero_is_valid() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run_merged(&mut p, "a", moved(1, 1.0), 0).unwrap();
        h.run_merged(&mut p, "b", moved(1, 2.0), 0).unwrap();
        assert_eq!(h.undo_len(), 1, "zero merge key should still merge");
    }

    // ==================== Transaction Tests ====================

    #[test]
    fn transaction_groups_commands() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        let mut tx = Transaction::new("batch move");
        tx.push(moved(1, 1.0));
        tx.push(moved(2, 2.0));
        h.run_transaction(&mut p, tx).unwrap();
        assert_eq!(h.undo_len(), 1, "transaction is single history entry");
        h.undo(&mut p);
        assert_eq!(p, start);
    }

    #[test]
    fn empty_transaction_does_nothing() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        let tx = Transaction::new("empty");
        h.run_transaction(&mut p, tx).unwrap();
        assert_eq!(h.undo_len(), 0);
    }

    #[test]
    fn transaction_builder_extend() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        let mut tx = Transaction::new("multi");
        tx.extend(vec![moved(1, 1.0), moved(2, 2.0), moved(1, 3.0)]);
        assert_eq!(tx.len(), 3);
        h.run_transaction(&mut p, tx).unwrap();
        assert_eq!(h.undo_len(), 1);
        h.undo(&mut p);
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
    fn failed_transaction_does_not_add_to_history() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        let mut tx = Transaction::new("bad");
        tx.push(moved(1, 1.0));
        tx.push(Command::Remove { node: NodeId(99) }); // This will fail
        assert!(h.run_transaction(&mut p, tx).is_err());
        assert_eq!(h.undo_len(), 0);
    }

    // ==================== State Tracking Tests ====================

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

    #[test]
    fn state_id_changes_on_every_edit() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        let state1 = h.state_id();
        h.run(&mut p, "a", moved(1, 1.0)).unwrap();
        let state2 = h.state_id();
        h.run(&mut p, "b", moved(1, 2.0)).unwrap();
        let state3 = h.state_id();
        h.undo(&mut p);
        let state4 = h.state_id();
        assert_ne!(state1, state2);
        assert_ne!(state2, state3);
        assert_ne!(state3, state4);
        assert_eq!(state2, state4, "undo returns to previous state");
    }

    #[test]
    fn state_id_unique_per_edit() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        let mut states = vec![h.state_id()];
        for i in 0..20 {
            h.run(&mut p, format!("edit {i}"), moved(1, i as f32)).unwrap();
            states.push(h.state_id());
        }
        // All consecutive states should be unique
        for i in 0..states.len() - 1 {
            for j in i + 1..states.len() {
                assert_ne!(
                    states[i], states[j],
                    "state at index {i} and {j} should not be equal"
                );
            }
        }
    }

    // ==================== Stack Management Tests ====================

    #[test]
    fn can_undo_and_redo_queries() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        assert!(!h.can_undo());
        assert!(!h.can_redo());
        h.run(&mut p, "a", moved(1, 1.0)).unwrap();
        assert!(h.can_undo());
        assert!(!h.can_redo());
        h.undo(&mut p);
        assert!(!h.can_undo());
        assert!(h.can_redo());
    }

    #[test]
    fn undo_len_and_redo_len() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        for i in 0..5 {
            h.run(&mut p, format!("edit {i}"), moved(1, i as f32)).unwrap();
        }
        assert_eq!(h.undo_len(), 5);
        assert_eq!(h.redo_len(), 0);
        h.undo(&mut p);
        assert_eq!(h.undo_len(), 4);
        assert_eq!(h.redo_len(), 1);
        h.undo(&mut p);
        assert_eq!(h.undo_len(), 3);
        assert_eq!(h.redo_len(), 2);
    }

    #[test]
    fn undo_and_redo_labels() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        h.run(&mut p, "first", moved(1, 1.0)).unwrap();
        h.run(&mut p, "second", moved(1, 2.0)).unwrap();
        assert_eq!(h.undo_label(), Some("second"));
        assert_eq!(h.redo_label(), None);
        h.undo(&mut p);
        assert_eq!(h.undo_label(), Some("first"));
        assert_eq!(h.redo_label(), Some("second"));
        h.undo(&mut p);
        assert_eq!(h.undo_label(), None);
        assert_eq!(h.redo_label(), Some("first"));
    }

    #[test]
    fn clear_resets_history() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        h.run(&mut p, "a", moved(1, 1.0)).unwrap();
        h.run(&mut p, "b", moved(1, 2.0)).unwrap();
        h.undo(&mut p);
        assert_eq!(h.undo_len(), 1);
        assert_eq!(h.redo_len(), 1);
        h.clear();
        assert_eq!(h.undo_len(), 0);
        assert_eq!(h.redo_len(), 0);
        assert!(!h.can_undo());
        assert!(!h.can_redo());
    }

    // ==================== Memory Efficiency Tests ====================

    #[test]
    fn history_respects_limit() {
        let (mut p, mut h) = (sample_project("t"), History::with_limit(5));
        for i in 0..10 {
            h.run(&mut p, format!("edit {i}"), moved(1, i as f32)).unwrap();
        }
        assert_eq!(h.undo_len(), 5, "history limited to max size");
    }

    #[test]
    fn large_history_1000_operations() {
        let (mut p, mut h) = (sample_project("t"), History::with_limit(1000));
        for i in 0..1000 {
            h.run(&mut p, format!("op {i}"), moved(1, (i % 100) as f32)).unwrap();
        }
        assert_eq!(h.undo_len(), 1000);
        // Verify undo works through all 1000 operations
        for _ in 0..100 {
            h.undo(&mut p);
        }
        assert_eq!(h.undo_len(), 900);
    }

    #[test]
    fn memory_usage_estimate() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        let empty_mem = h.memory_usage();
        for i in 0..10 {
            h.run(&mut p, format!("edit {i}"), moved(1, i as f32)).unwrap();
        }
        let full_mem = h.memory_usage();
        assert!(full_mem > empty_mem, "memory usage grows with history");
    }

    #[test]
    fn custom_history_limit() {
        let (mut p, mut h) = (sample_project("t"), History::with_limit(3));
        h.run(&mut p, "a", moved(1, 1.0)).unwrap();
        h.run(&mut p, "b", moved(1, 2.0)).unwrap();
        h.run(&mut p, "c", moved(1, 3.0)).unwrap();
        h.run(&mut p, "d", moved(1, 4.0)).unwrap();
        assert_eq!(h.undo_len(), 3);
        // Oldest entry "a" should be dropped
        h.undo(&mut p);
        h.undo(&mut p);
        h.undo(&mut p);
        assert!(h.undo(&mut p).is_none());
    }

    // ==================== Error Recovery Tests ====================

    #[test]
    fn illegal_edits_are_refused() {
        let mut p = sample_project("t");
        Command::Reparent { node: NodeId(2), parent: Some(NodeId(1)), index: 0 }
            .apply(&mut p)
            .unwrap();
        let cycle = Command::Reparent { node: NodeId(1), parent: Some(NodeId(2)), index: 0 };
        assert_eq!(cycle.apply(&mut p), Err(CoreError::Cycle(NodeId(1))));
        let used = Command::PutMesh { id: AssetId(1), to: None };
        assert_eq!(used.apply(&mut p), Err(CoreError::AssetInUse(AssetId(1))));
        assert!(moved(1, f32::NAN).apply(&mut p).is_err());
    }

    #[test]
    fn failed_command_does_not_add_to_history() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run(&mut p, "valid", moved(1, 1.0)).unwrap();
        let len_before = h.undo_len();
        let result = h.run(&mut p, "invalid", Command::Remove { node: NodeId(99) });
        assert!(result.is_err());
        assert_eq!(h.undo_len(), len_before, "failed command not added to history");
        assert_eq!(p, start, "project unchanged after failed command");
    }

    // ==================== Complex Workflow Tests ====================

    #[test]
    fn complex_undo_redo_dance() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run(&mut p, "a", moved(1, 1.0)).unwrap();
        h.run(&mut p, "b", moved(1, 2.0)).unwrap();
        h.run(&mut p, "c", moved(1, 3.0)).unwrap();
        // Undo all
        h.undo(&mut p);
        h.undo(&mut p);
        h.undo(&mut p);
        assert_eq!(p, start);
        // Redo first two
        h.redo(&mut p);
        h.redo(&mut p);
        // Branch with new command
        h.run(&mut p, "d", moved(1, 4.0)).unwrap();
        // Should have cleared redo of "c"
        assert!(h.redo(&mut p).is_none());
        // Undo all from new branch
        h.undo(&mut p);
        h.undo(&mut p);
        h.undo(&mut p);
        assert_eq!(p, start);
    }

    #[test]
    fn alternating_undo_redo_with_branching() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run(&mut p, "a", moved(1, 1.0)).unwrap();
        let state_a = p.clone();
        h.undo(&mut p);
        assert_eq!(p, start);
        h.redo(&mut p);
        assert_eq!(p, state_a);
        h.run(&mut p, "b", moved(1, 2.0)).unwrap();
        h.undo(&mut p);
        assert_eq!(p, state_a);
        h.undo(&mut p);
        assert_eq!(p, start);
    }

    #[test]
    fn deep_undo_redo_chain() {
        let start = sample_project("t");
        let (mut p, mut h) = (sample_project("t"), History::default());
        let depth = 50;
        for i in 0..depth {
            h.run(&mut p, format!("edit {i}"), moved(1, i as f32)).unwrap();
        }
        // Undo all
        for _ in 0..depth {
            h.undo(&mut p);
        }
        assert_eq!(p, start);
        // Redo all
        for _ in 0..depth {
            h.redo(&mut p);
        }
        // Undo all again
        for _ in 0..depth {
            h.undo(&mut p);
        }
        assert_eq!(p, start);
    }

    // ==================== Stress Tests ====================

    #[test]
    fn stress_rapid_undo_redo() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        for i in 0..100 {
            h.run(&mut p, format!("op {i}"), moved(1, (i % 10) as f32)).unwrap();
        }
        for _ in 0..50 {
            h.undo(&mut p);
            h.redo(&mut p);
        }
        assert_eq!(h.undo_len(), 100);
    }

    #[test]
    fn stress_many_merges() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        for i in 0..200 {
            h.run_merged(&mut p, "drag", moved(1, (i % 50) as f32), 42).unwrap();
        }
        assert_eq!(h.undo_len(), 1, "all merges into single entry");
        h.seal();
        h.run_merged(&mut p, "drag", moved(1, 50.0), 42).unwrap();
        assert_eq!(h.undo_len(), 2, "new entry after seal");
    }

    #[test]
    fn stress_branching_at_various_depths() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        // Create a chain
        for i in 0..20 {
            h.run(&mut p, format!("chain {i}"), moved(1, i as f32)).unwrap();
        }
        // Go back and branch at different points
        for _ in 0..10 {
            h.undo(&mut p);
        }
        h.run(&mut p, "branch1", moved(1, 100.0)).unwrap();
        assert_eq!(h.redo_len(), 0);

        for _ in 0..5 {
            h.undo(&mut p);
        }
        h.run(&mut p, "branch2", moved(1, 200.0)).unwrap();
        assert_eq!(h.redo_len(), 0);
    }

    // ==================== Edge Cases ====================

    #[test]
    fn command_with_empty_string_label() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        h.run(&mut p, "", moved(1, 1.0)).unwrap();
        assert_eq!(h.undo_label(), Some(""));
    }

    #[test]
    fn command_with_very_long_label() {
        let (mut p, mut h) = (sample_project("t"), History::default());
        let long_label = "x".repeat(10000);
        h.run(&mut p, long_label.clone(), moved(1, 1.0)).unwrap();
        assert_eq!(h.undo_label(), Some(long_label.as_str()));
    }

    #[test]
    fn many_failed_commands_dont_affect_history() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        h.run(&mut p, "valid", moved(1, 1.0)).unwrap();
        for _ in 0..50 {
            let _ = h.run(&mut p, "invalid", Command::Remove { node: NodeId(99) });
        }
        assert_eq!(h.undo_len(), 1);
    }

    #[test]
    fn maximum_state_id_doesn_overflow() {
        let (mut p, mut h) = (sample_project("t"), History::with_limit(1000));
        // We can safely run many commands without state_id overflowing in practice
        for i in 0..1000 {
            h.run(&mut p, format!("op {i}"), moved(1, (i % 100) as f32)).unwrap();
            let state = h.state_id();
            assert!(state > 0, "state_id should always be positive after operations");
        }
    }

    #[test]
    fn very_deep_batches() {
        let start = sample_project("t");
        let (mut p, mut h) = (start.clone(), History::default());
        let mut batch = vec![];
        for i in 0..100 {
            batch.push(moved(1, (i % 10) as f32));
        }
        h.run(&mut p, "big batch", Command::Batch(batch)).unwrap();
        assert_eq!(h.undo_len(), 1);
        h.undo(&mut p);
        assert_eq!(p, start);
    }

    #[test]
    fn transaction_into_command() {
        let mut tx = Transaction::new("test");
        tx.push(moved(1, 1.0));
        tx.push(moved(2, 2.0));
        let cmd = tx.into_command();
        if let Command::Batch(cmds) = cmd {
            assert_eq!(cmds.len(), 2);
        } else {
            panic!("transaction should convert to batch");
        }
    }

    #[test]
    fn transaction_from_command() {
        let cmd: Command = Transaction::new("test").into();
        if let Command::Batch(cmds) = cmd {
            assert!(cmds.is_empty());
        } else {
            panic!("empty transaction should convert to empty batch");
        }
    }
}
