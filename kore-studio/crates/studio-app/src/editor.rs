//! Editor state and actions.

use crate::shot_edit::{in_layer, Item};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use studio_core::animation::{self, on_node, Frame, KeyClipboard};
use studio_core::gizmo::{top_level, Mode};
use studio_core::glam::{Quat, Vec3};
use studio_core::pick::pick;
use studio_core::timeline::{self, Clip, Ease, Key, Play, Property, Shot, Timeline, TrackId};
use studio_core::view::{OrbitCamera, Ray, View};
use studio_core::{AssetId, Command, History, MeshSource, Node, NodeId, NodeKind, Project, Subtree, Transform};
use studio_killer::film;
use studio_project::{Autosaver, ContainerStore, ProjectStore};

const AUTOSAVE_EVERY: Duration = Duration::from_secs(10);

pub struct Message {
    pub text: String,
    pub is_error: bool,
}

/// A value that can be animated.
pub type Value = (TrackId, [f32; 4]);

/// Chosen keys, all in one clip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeySelection {
    pub clip: String,
    pub keys: Vec<(TrackId, f32)>,
}

/// The shot under the playhead.
#[derive(Clone, Debug, PartialEq)]
pub struct Here {
    pub cut: usize,
    pub name: String,
    /// Seconds since its start.
    pub local: f32,
}

/// What a drag started from. Every step is worked out from here.
struct DragStart {
    key: u64,
    timeline: Arc<Timeline>,
    posed: Project,
}

pub struct Editor {
    project: Project,
    /// The film at `time`: what the viewport and the inspector show.
    frame: Frame,
    time: f32,
    pub playing: bool,
    pub looping: bool,
    /// Changes become keys at the playhead.
    pub auto_key: bool,
    pub keys: KeySelection,
    /// Layer, effect or caption that is edited, with the name of its shot.
    pub(crate) chosen: Option<(String, Item)>,
    pub clipboard: KeyClipboard,
    /// Times that are dragged or typed on the timeline go to whole frames.
    pub snap_frames: bool,
    /// Track in the curve editor.
    pub track: Option<(String, TrackId)>,
    drag: Option<DragStart>,
    history: History,
    pub selection: Vec<NodeId>,
    /// Groups shown closed in the outliner.
    pub closed: BTreeSet<NodeId>,
    pub camera: OrbitCamera,
    /// Look through the project's render camera.
    pub through_camera: bool,
    pub mode: Mode,
    pub local_axes: bool,
    pub snap: bool,
    pub grid: bool,
    /// Folder of the project; `None` until the first save.
    dir: Option<PathBuf>,
    /// Autosave folder for projects that were never saved.
    unsaved_dir: PathBuf,
    store: Arc<dyn ProjectStore>,
    autosaver: Autosaver,
    pub message: Option<Message>,
    /// Unsaved work found next to an opened project, until the user decides.
    pub recovery: Option<Box<Project>>,
    /// Angles typed or dragged last, so that they do not jump to an equal set.
    euler: Option<(NodeId, Quat, Vec3)>,
}

impl Editor {
    /// Starts with a new project. `data` is the app's own folder.
    pub fn new(data: &Path) -> Editor {
        let store: Arc<dyn ProjectStore> = Arc::new(ContainerStore);
        let unsaved_dir = data.join("unsaved");
        let mut e = Editor {
            project: Project::new("Untitled"),
            frame: Frame { first: Project::new(""), second: None, captions: Vec::new() },
            time: 0.0,
            playing: false,
            looping: true,
            auto_key: false,
            keys: KeySelection::default(),
            chosen: None,
            clipboard: KeyClipboard::default(),
            snap_frames: true,
            track: None,
            drag: None,
            history: History::default(),
            selection: Vec::new(),
            closed: BTreeSet::new(),
            camera: OrbitCamera::default(),
            through_camera: false,
            mode: Mode::Move,
            local_axes: false,
            snap: false,
            grid: true,
            dir: None,
            autosaver: Autosaver::new(store.clone(), unsaved_dir.clone(), AUTOSAVE_EVERY),
            unsaved_dir,
            store,
            message: None,
            recovery: None,
            euler: None,
        };
        e.new_project();
        // Only at start: later, "New" has already asked about unsaved work.
        e.look_for_recovery();
        e
    }

    pub fn project(&self) -> &Project {
        &self.project
    }
    /// The project as it is at the playhead. In a dissolve: the shot that is seen more.
    pub fn posed(&self) -> &Project {
        match &self.frame.second {
            Some((p, amount)) if *amount >= 0.5 => p,
            _ => &self.frame.first,
        }
    }
    /// Both shots at the playhead, as the film shows them.
    pub fn film_frame(&self) -> &Frame {
        &self.frame
    }
    pub fn history(&self) -> &History {
        &self.history
    }
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    pub fn say(&mut self, text: impl Into<String>) {
        let text = text.into();
        log::info!("{text}");
        self.message = Some(Message { text, is_error: false });
    }

    pub fn fail(&mut self, text: impl Into<String>) {
        let text = text.into();
        log::error!("{text}");
        self.message = Some(Message { text, is_error: true });
    }

    // ------------------------------------------------------------ files

    fn replace(&mut self, project: Project, dir: Option<PathBuf>) {
        self.project = project;
        (self.time, self.playing) = (0.0, false);
        self.keys = KeySelection::default();
        self.chosen = None;
        self.clipboard = KeyClipboard::default();
        self.track = None;
        self.drag = None;
        self.refresh();
        self.history = History::default();
        self.selection.clear();
        self.euler = None;
        self.through_camera = false;
        self.recovery = None;
        self.closed = self.big_groups();
        self.camera = OrbitCamera::default();
        self.look_from_film_camera();
        let folder = dir.clone().unwrap_or_else(|| self.unsaved_dir.clone());
        self.autosaver = Autosaver::new(self.store.clone(), folder, AUTOSAVE_EVERY);
        self.dir = dir;
    }

    /// Characters and imported models have many parts: show them closed.
    fn big_groups(&self) -> BTreeSet<NodeId> {
        self.project.scene().iter().filter(|(_, n)| n.children.len() > 6).map(|(id, _)| id).collect()
    }

    fn look_for_recovery(&mut self) {
        let folder = self.dir.clone().unwrap_or_else(|| self.unsaved_dir.clone());
        match self.store.load_autosave(&folder) {
            Ok(Some(p)) if p != self.project => self.recovery = Some(Box::new(p)),
            Ok(_) => {}
            Err(e) => log::warn!("autosave ignored: {e}"),
        }
    }

    pub fn new_project(&mut self) {
        match studio_killer::starter_project("Untitled") {
            Ok(p) => self.replace(p, None),
            Err(e) => self.fail(e.to_string()),
        }
    }

    pub fn open(&mut self, path: &Path) {
        let dir = studio_project::project_dir(path);
        match self.store.load(&dir) {
            Ok(p) => {
                self.replace(p, Some(dir));
                self.look_for_recovery();
                self.say(format!("Opened {:?}", self.project.name()));
            }
            Err(e) => self.fail(format!("Cannot open: {e}")),
        }
    }

    /// Saves to the project folder. False when there is none yet or on error.
    pub fn save(&mut self) -> bool {
        let Some(dir) = self.dir.clone() else { return false };
        match self.store.save(&dir, &self.project) {
            Ok(()) => {
                self.history.mark_saved();
                self.autosaver.saved();
                self.say(format!("Saved to {}", dir.display()));
                true
            }
            Err(e) => {
                self.fail(format!("Not saved: {e}"));
                false
            }
        }
    }

    pub fn save_as(&mut self, dir: &Path) -> bool {
        if self.store.exists(dir) && self.dir.as_deref() != Some(dir) {
            self.fail(format!("{} already holds another project; choose an empty folder", dir.display()));
            return false;
        }
        // The work now belongs to the new folder.
        self.autosaver.saved();
        self.dir = Some(dir.to_path_buf());
        self.autosaver = Autosaver::new(self.store.clone(), dir.to_path_buf(), AUTOSAVE_EVERY);
        self.save()
    }

    pub fn recover(&mut self) {
        if let Some(p) = self.recovery.take() {
            let dir = self.dir.clone();
            self.replace(*p, dir);
            self.history.mark_unsaved();
            self.say("Unsaved work recovered. Save to keep it.");
        }
    }

    /// Drops the autosave, on the user's request.
    pub fn discard_unsaved(&mut self) {
        self.recovery = None;
        self.autosaver.saved();
    }

    /// Call every frame.
    pub fn autosave(&mut self) {
        // The found work must stay on disk until the user has decided.
        if self.recovery.is_none() {
            self.autosaver.tick(&self.project, self.history.state_id(), self.history.is_dirty());
        }
    }

    pub fn import(&mut self, path: &Path) {
        match studio_import::import_file(&self.project, path) {
            Ok(i) => {
                let label = format!("Import {}", path.file_name().unwrap_or_default().to_string_lossy());
                if self.run(&label, i.command) {
                    self.selection = vec![i.root];
                    self.closed.extend(self.big_groups());
                    self.closed.insert(i.root);
                    self.frame(true);
                    self.say(format!("{label}: {}", i.report));
                }
            }
            Err(e) => self.fail(format!("Import failed: {e}")),
        }
    }

    /// The project as Killer text.
    pub fn script(&self) -> String {
        studio_killer::to_killer(&self.project)
    }

    /// Makes the project what the script says, as one undo step.
    pub fn apply_script(&mut self, text: &str) -> Result<(), String> {
        let stage = killer_vm::run_killer_stage(text).map_err(|e| e.0)?;
        let wanted: BTreeSet<u64> =
            stage.meshes.iter().filter(|m| m.shape == killer_vm::stage::StageShape::Stored).map(|m| m.id).collect();
        let stored = self
            .project
            .meshes()
            .iter()
            .filter(|(id, m)| wanted.contains(&id.0) && m.source == MeshSource::Imported)
            .map(|(id, m)| (id.0, m.data.clone()))
            .collect();
        let new = studio_killer::build(&stage, stored).map_err(|e| e.0)?;
        self.run("Edit script", Command::Replace(Box::new(new)));
        Ok(())
    }

    pub fn bake_simulations(&mut self) -> Result<String, String> {
        use studio_world::bake;

        let w = self.project.shared_world();
        if w.simulations.is_empty() {
            return Err("No simulations to bake".into());
        }

        let mut report = String::new();
        let mut order: Vec<&String> = w.simulations.keys().collect();
        order.sort_by_key(|n| w.simulations[*n].follow.as_ref().is_some());

        for name in order {
            let b = bake(&mut self.project, name).map_err(|e| e.to_string())?;
            b.command().apply(&mut self.project).map_err(|e| e.to_string())?;
            report.push_str(&format!("✓ {}: {} keys\n", name, b.keys));
        }
        Ok(report)
    }

    // ------------------------------------------------------------ edits

    pub fn run(&mut self, label: &str, cmd: Command) -> bool {
        match self.history.run(&mut self.project, label, cmd) {
            Ok(()) => {
                self.changed();
                true
            }
            Err(e) => {
                self.fail(format!("{label}: {e}"));
                false
            }
        }
    }

    /// For drags and sliders: calls with one key join into one undo step until
    /// [`Editor::end_drag`].
    pub fn run_merged(&mut self, label: &str, cmd: Command, key: u64) {
        if let Err(e) = self.history.run_merged(&mut self.project, label, cmd, key) {
            self.fail(format!("{label}: {e}"));
        }
        self.changed();
    }

    pub fn end_drag(&mut self) {
        self.drag = None;
        self.history.seal();
    }

    pub fn undo(&mut self) {
        if let Some(l) = self.history.undo(&mut self.project) {
            self.changed();
            self.say(format!("Undo: {l}"));
        }
    }

    pub fn redo(&mut self) {
        if let Some(l) = self.history.redo(&mut self.project) {
            self.changed();
            self.say(format!("Redo: {l}"));
        }
    }

    /// Call after every change of the project.
    fn changed(&mut self) {
        self.selection.retain(|id| self.project.scene().contains(*id));
        let t = self.project.timeline();
        let clip = t.clips.get(&self.keys.clip);
        let there = |(id, time): &(TrackId, f32)| {
            clip.and_then(|c| c.tracks.get(id)).is_some_and(|keys| keys.iter().any(|k| k.time == *time))
        };
        self.keys.keys.retain(there);
        self.track.take_if(|(c, id)| t.clips.get(c).is_none_or(|c| !c.tracks.contains_key(id)));
        self.refresh();
    }

    fn refresh(&mut self) {
        self.time = self.time.clamp(0.0, self.film_seconds());
        self.frame = film::posed_at(&self.project, self.time);
    }

    // ------------------------------------------------------------ time

    pub fn time(&self) -> f32 {
        self.time
    }

    pub fn film_seconds(&self) -> f32 {
        animation::film_seconds(&self.project)
    }

    pub fn fps(&self) -> u32 {
        self.project.settings().fps
    }

    pub fn set_time(&mut self, t: f32) {
        if t != self.time {
            self.time = t;
            self.refresh();
        }
    }

    /// Moves the playhead, to the nearest frame while times snap.
    pub fn scrub(&mut self, t: f32) {
        self.playing = false;
        self.set_time(animation::moved_time(t, 0.0, self.snap_fps()).min(self.film_seconds()));
    }

    pub fn play_or_pause(&mut self) {
        self.playing ^= true;
        if self.playing && !self.looping && self.time >= self.film_seconds() - 1e-3 {
            self.set_time(0.0);
        }
        if !self.playing {
            self.scrub(self.time);
        }
    }

    /// Call every frame with the seconds since the last one.
    pub fn tick(&mut self, dt: f32) {
        if !self.playing {
            return;
        }
        let (end, t) = (self.film_seconds(), self.time + dt);
        if t < end {
            self.set_time(t);
        } else if self.looping {
            self.set_time(t % end.max(1e-3));
        } else {
            self.playing = false;
            self.set_time(end);
        }
    }

    pub fn here(&self) -> Option<Here> {
        let t = self.project.timeline();
        let m = t.locate(self.time)?;
        let (cut, local) = match m.next {
            Some((cut, local, amount)) if amount >= 0.5 => (cut, local),
            _ => (m.cut, m.local),
        };
        Some(Here { cut, name: t.cuts.get(cut)?.shot.clone(), local })
    }

    pub fn shot(&self, name: &str) -> Option<&Shot> {
        self.project.timeline().shots.get(name)
    }

    // ------------------------------------------------------------ keys

    /// The topmost clip at the playhead that moves this value, and the time in it.
    fn animated_by(&self, t: &Timeline, id: TrackId) -> Option<(String, f32)> {
        let here = self.here()?;
        let shot = t.shots.get(&here.name)?;
        shot.plays.iter().rev().filter(|p| !p.add).find_map(|p| {
            let c = t.clips.get(&p.clip)?;
            let (time, _) = p.clip_time(here.local, shot.seconds, c.seconds)?;
            c.tracks.contains_key(&id).then(|| (p.clip.clone(), time))
        })
    }

    pub fn is_animated(&self, id: TrackId) -> bool {
        self.animated_by(self.project.timeline(), id).is_some()
    }

    /// Gives the project a first shot, which auto-key needs.
    pub fn need_a_shot(&mut self) {
        if self.project.timeline().cuts.is_empty() {
            self.run("Add shot", animation::first_shot(&self.project));
        }
    }

    pub fn toggle_auto_key(&mut self) {
        self.auto_key ^= true;
        if self.auto_key {
            self.need_a_shot();
        }
    }

    /// Changes values that can be animated: with auto-key as keys at the
    /// playhead, without it in the scene itself. Calls with one `key` join into
    /// one undo step; they must name the same values.
    pub fn edit_values(&mut self, label: &str, values: &[Value], key: u64) {
        if values.is_empty() {
            return;
        }
        self.playing = false;
        if self.drag.as_ref().is_none_or(|d| d.key != key) {
            self.drag = Some(DragStart { key, timeline: self.project.shared_timeline(), posed: self.posed().clone() });
        }
        let result = if self.auto_key { self.values_as_keys(values) } else { self.values_as_scene(values) };
        match result {
            Ok(c) => self.run_merged(label, c, key),
            Err(e) => self.fail(e),
        }
    }

    fn values_as_scene(&self, values: &[Value]) -> Result<Command, String> {
        let mut p = self.project.clone();
        for (id, v) in values {
            if self.animated_by(self.project.timeline(), *id).is_some() {
                return Err("This is animated here. Turn on Auto-key to change it at this time.".into());
            }
            animation::write(&mut p, *id, *v);
        }
        let mut out = Vec::new();
        let targets: BTreeSet<_> = values.iter().map(|(id, _)| id.target).collect();
        for t in targets {
            match t {
                timeline::Target::Node(n) => {
                    let Some(node) = p.scene().get(NodeId(n)) else { continue };
                    out.push(Command::SetTransform { node: NodeId(n), to: node.transform });
                    out.push(Command::SetKind { node: NodeId(n), to: node.kind });
                }
                timeline::Target::Material(m) => {
                    let to = p.materials().get(&AssetId(m)).cloned();
                    out.push(Command::PutMaterial { id: AssetId(m), to });
                }
            }
        }
        Ok(Command::Batch(out))
    }

    fn values_as_keys(&self, values: &[Value]) -> Result<Command, String> {
        let (Some(here), Some(start)) = (self.here(), &self.drag) else { return Err("There is no shot here.".into()) };
        let t = &*start.timeline;
        // By clip: the time in it and the new values.
        let mut groups: BTreeMap<String, (f32, Vec<Value>)> = BTreeMap::new();
        let own = animation::keys_clip(&here.name);
        let layer = match self.chosen_item() {
            Some(Item::Layer(i)) => Some(i),
            _ => None,
        };
        for (id, v) in values {
            if let (Some(i), Some(shot)) = (layer, t.shots.get(&here.name)) {
                if let (Some(p), Some((time, now))) = (shot.plays.get(i), in_layer(t, shot, i, here.local, *id)) {
                    let v = if p.add { offset(&start.posed, *id, *v, now, p.weight)? } else { *v };
                    groups.entry(p.clip.clone()).or_insert((time, Vec::new())).1.push((*id, v));
                    continue;
                }
            }
            let (clip, time) = self.animated_by(t, *id).unwrap_or((own.clone(), here.local));
            let mut v = *v;
            // Clips above (hand-held camera, for one) add to this one: take their part out again.
            let below = t.clips.get(&clip).and_then(|c| timeline::sample(id.property, c.tracks.get(id)?, time));
            if let (Some(below), Some(seen)) = (below, animation::read(&start.posed, *id)) {
                if below != seen && !matches!(id.property, Property::Rotation | Property::LookAt | Property::Scale) {
                    (0..4).for_each(|i| v[i] -= seen[i] - below[i]);
                }
            }
            groups.entry(clip).or_insert((time, Vec::new())).1.push((*id, v));
        }
        let mut out = Vec::new();
        for (clip, (time, values)) in groups {
            if t.clips.contains_key(&clip) && self.plays_clip(t, &here.name, &clip) {
                let c = animation::insert_keys(t, &clip, time, &values, Ease::InOut).map_err(|e| e.to_string())?;
                out.push(c);
                continue;
            }
            let mut shot = t.shots.get(&here.name).cloned().ok_or("the shot is gone")?;
            let name = animation::free_name(|n| t.clips.contains_key(n), &clip);
            let tracks = values.iter().map(|(id, v)| (*id, vec![Key { time, value: *v, ease: Ease::InOut }])).collect();
            shot.plays.push(Play::new(&name));
            let clip = Clip { seconds: shot.seconds, tracks };
            out.push(Command::PutClip { name, to: Some(Box::new(clip)) });
            out.push(Command::PutShot { name: here.name.clone(), to: Some(Box::new(shot)) });
        }
        Ok(Command::Batch(out))
    }

    fn plays_clip(&self, t: &Timeline, shot: &str, clip: &str) -> bool {
        t.shots.get(shot).is_some_and(|s| s.plays.iter().any(|p| p.clip == clip))
    }

    /// Moves nodes. `properties` are the ones the tool changes.
    pub fn edit_transforms(&mut self, label: &str, moved: &[(NodeId, Transform)], properties: &[Property], key: u64) {
        let mut values = Vec::new();
        for (node, to) in moved {
            for p in properties {
                let aim = on_node(*node, Property::LookAt);
                if *p == Property::Rotation && self.animated_by(self.project.timeline(), aim).is_some() {
                    // The node follows an aim: move the aim, at the distance it had.
                    let from = self.drag.as_ref().filter(|d| d.key == key).map_or(self.posed(), |d| &d.posed);
                    let distance = self.aim_distance(from, *node);
                    let v = to.translation + to.rotation * Vec3::NEG_Z * distance;
                    values.push((aim, timeline::vector(v.to_array())));
                    continue;
                }
                let v = match p {
                    Property::Position => timeline::vector(to.translation.to_array()),
                    Property::Rotation => to.rotation.to_array(),
                    _ => timeline::vector(to.scale.to_array()),
                };
                values.push((on_node(*node, *p), v));
            }
        }
        self.edit_values(label, &values, key);
    }

    /// Distance from a node to what its aim track points at.
    fn aim_distance(&self, posed: &Project, node: NodeId) -> f32 {
        let id = on_node(node, Property::LookAt);
        let t = self.project.timeline();
        let place = posed.scene().get(node).map_or(Vec3::ZERO, |n| n.transform.translation);
        self.animated_by(t, id)
            .and_then(|(clip, time)| timeline::sample(id.property, t.clips.get(&clip)?.tracks.get(&id)?, time))
            .map_or(5.0, |v| (Vec3::new(v[0], v[1], v[2]) - place).length())
            .max(0.1)
    }

    /// Sets keys for place, turn and size of the selection (and the lens of a camera).
    pub fn key_selection(&mut self) {
        self.need_a_shot();
        let mut values = Vec::new();
        for id in &self.selection {
            let Some(n) = self.posed().scene().get(*id) else { continue };
            for p in [Property::Position, Property::Rotation, Property::Scale] {
                let aimed = self.animated_by(self.project.timeline(), on_node(*id, Property::LookAt)).is_some();
                if !(aimed && p == Property::Rotation) {
                    values.extend(animation::read(self.posed(), on_node(*id, p)).map(|v| (on_node(*id, p), v)));
                }
            }
            if matches!(n.kind, NodeKind::Camera(_)) {
                let lens = on_node(*id, Property::Lens);
                values.extend(animation::read(self.posed(), lens).map(|v| (lens, v)));
            }
        }
        if values.is_empty() {
            return self.say("Select something first, then set keys for it.");
        }
        let auto = std::mem::replace(&mut self.auto_key, true);
        self.end_drag();
        self.edit_values("Set keys", &values, u64::MAX);
        self.end_drag();
        self.auto_key = auto;
    }

    pub fn delete_keys(&mut self) {
        let c = animation::delete_keys(self.project.timeline(), &self.keys.clip, &self.keys.keys);
        match c {
            Ok(c) => drop(self.run("Delete keys", c)),
            Err(e) => self.fail(e.to_string()),
        }
    }

    pub fn set_ease(&mut self, ease: Ease) {
        match animation::set_ease(self.project.timeline(), &self.keys.clip, &self.keys.keys, ease) {
            Ok(c) => drop(self.run("Change curve", c)),
            Err(e) => self.fail(e.to_string()),
        }
    }

    // ------------------------------------------------------------ shots

    pub fn put_shot(&mut self, label: &str, name: &str, shot: Shot, key: u64) {
        self.run_merged(label, Command::PutShot { name: name.into(), to: Some(Box::new(shot)) }, key);
    }

    /// A copy of the current shot's camera and length after it, with no clips.
    pub fn add_shot(&mut self) {
        let Some(here) = self.here() else { return self.need_a_shot() };
        let t = self.project.timeline();
        let name = animation::free_name(|n| t.shots.contains_key(n), &format!("Shot {}", t.cuts.len() + 1));
        let mut shot = Shot::new(2.0);
        shot.camera = self.shot(&here.name).and_then(|s| s.camera);
        let mut cuts = t.cuts.clone();
        cuts.insert(here.cut + 1, timeline::Cut { shot: name.clone(), dissolve: 0.0 });
        let put = Command::PutShot { name, to: Some(Box::new(shot)) };
        if self.run("Add shot", Command::Batch(vec![put, Command::SetCuts(cuts)])) {
            let start = self.project.timeline().starts()[here.cut + 1];
            self.scrub(start);
        }
    }

    /// Takes the shot out of the film. Its clips stay in the project.
    pub fn remove_shot(&mut self, cut: usize) {
        let t = self.project.timeline();
        let mut cuts = t.cuts.clone();
        if cut >= cuts.len() {
            return;
        }
        let name = cuts.remove(cut).shot;
        if let Some(first) = cuts.first_mut() {
            first.dissolve = 0.0;
        }
        let mut all = Vec::new();
        let last = !cuts.iter().any(|c| c.shot == name);
        all.push(Command::SetCuts(cuts));
        if last {
            all.push(Command::SetAudio(Box::new(t.audio.with_shot(&name, None))));
            all.push(Command::PutShot { name, to: None });
        }
        self.run("Remove shot", Command::Batch(all));
    }

    pub fn rename_shot(&mut self, from: &str, to: &str, key: u64) {
        let t = self.project.timeline();
        let Some(shot) = t.shots.get(from).filter(|_| !t.shots.contains_key(to)) else { return };
        let mut cuts = t.cuts.clone();
        cuts.iter_mut().filter(|c| c.shot == from).for_each(|c| c.shot = to.into());
        let all = vec![
            Command::PutShot { name: to.into(), to: Some(Box::new(shot.clone())) },
            Command::SetCuts(cuts),
            Command::SetAudio(Box::new(t.audio.with_shot(from, Some(to)))),
            Command::PutShot { name: from.into(), to: None },
        ];
        self.run_merged("Rename shot", Command::Batch(all), key);
    }

    /// `add` keeps the current selection and toggles `id`.
    pub fn select(&mut self, id: Option<NodeId>, add: bool) {
        // Keys may still go into the chosen layer.
        if id.is_some() && !matches!(self.chosen, Some((_, Item::Layer(_)))) {
            self.chosen = None;
        }
        // Show it in the outliner.
        let mut above = id.and_then(|i| self.project.scene().get(i)?.parent);
        while let Some(p) = above {
            self.closed.remove(&p);
            above = self.project.scene().get(p).and_then(|n| n.parent);
        }
        match id {
            Some(id) if add => match self.selection.iter().position(|s| *s == id) {
                Some(i) => drop(self.selection.remove(i)),
                None => self.selection.push(id),
            },
            Some(id) => self.selection = vec![id],
            None if !add => self.selection.clear(),
            None => {}
        }
    }

    /// Inserts one node under the scene root and selects it.
    pub(crate) fn add(&mut self, node: Node, mut assets: Vec<Command>) {
        let id = self.project.scene().next_id();
        let label = format!("Add {}", node.name);
        let index = self.project.scene().roots().len();
        assets.push(Command::Insert { parent: None, index, tree: Subtree::single(id, node) });
        if self.run(&label, Command::Batch(assets)) {
            self.selection = vec![id];
        }
    }

    /// Spot and area lights of the Add menu (the sun and the lamp come from the library file).
    pub fn add_light(&mut self, kind: studio_core::LightKind) {
        use studio_core::{Light, LightKind};
        let t = self.camera.target;
        let (name, light) = match kind {
            LightKind::Directional => ("Sun", Light::default()),
            LightKind::Point => ("Lamp", Light { kind, intensity: 3.0, casts_shadow: false, ..Light::default() }),
            LightKind::Spot | LightKind::Area => crate::light_panel::new_lamp(kind),
        };
        let transform = Transform::looking_at(t + Vec3::new(2.0, 4.0, 2.0), t);
        self.add(Node::new(name, NodeKind::Light(light)).with_transform(transform), Vec::new());
    }

    pub fn delete_selected(&mut self) {
        let ids = top_level(self.project.scene(), &self.selection);
        if !ids.is_empty() {
            let scene = self.project.scene();
            let all: Vec<NodeId> = ids.iter().flat_map(|id| scene.descendants(*id)).collect();
            // Their tracks, shots' cameras and effects go first.
            let mut commands = animation::forget_nodes(&self.project, &all);
            commands.extend(ids.into_iter().map(|node| Command::Remove { node }));
            self.run("Delete", Command::Batch(commands));
        }
    }

    /// Copies share meshes and materials with their originals.
    pub fn duplicate_selected(&mut self) {
        let scene = self.project.scene();
        let mut next = scene.next_id().0;
        let (mut commands, mut roots) = (Vec::new(), Vec::new());
        for id in top_level(scene, &self.selection) {
            let ids = scene.descendants(id);
            let new_id = |old: NodeId| NodeId(next + ids.iter().position(|i| *i == old).unwrap_or(0) as u64);
            let nodes: Vec<(NodeId, Node)> = ids
                .iter()
                .filter_map(|old| Some((*old, scene.get(*old)?.clone())))
                .map(|(old, mut n)| {
                    n.children = n.children.iter().map(|c| new_id(*c)).collect();
                    if old == id {
                        n.name += " copy";
                    } else {
                        n.parent = n.parent.map(new_id);
                    }
                    (new_id(old), n)
                })
                .collect();
            let parent = scene.get(id).and_then(|n| n.parent);
            // Earlier copies of this batch may sit under the same parent.
            let index = scene.siblings(parent).map_or(0, |s| s.len());
            commands.push(Command::Insert { parent, index, tree: Subtree { root: new_id(id), nodes } });
            roots.push(new_id(id));
            next += ids.len() as u64;
        }
        if !commands.is_empty() && self.run("Duplicate", Command::Batch(commands)) {
            self.selection = roots;
        }
    }

    /// Moves a node under another one without moving it in the world.
    pub fn reparent(&mut self, node: NodeId, parent: Option<NodeId>) {
        let scene = self.project.scene();
        let Some(n) = scene.get(node) else { return };
        if n.parent == parent || Some(node) == parent {
            return;
        }
        let above = parent.map_or(Default::default(), |p| scene.world(p));
        let local = above.inverse() * scene.world(node);
        let index = scene.siblings(parent).map_or(0, |s| s.len());
        let mut commands = vec![Command::Reparent { node, parent, index }];
        // Impossible under a parent that is scaled to nothing.
        if local.is_finite() {
            commands.push(Command::SetTransform { node, to: Transform::from_matrix(&local) });
        }
        self.run("Move in outliner", Command::Batch(commands));
    }

    // ------------------------------------------------------------ view

    /// Frames the selection, or everything.
    pub fn frame(&mut self, selected: bool) {
        let ids = if selected { self.selection.clone() } else { Vec::new() };
        let mut b = self.posed().bounds(&ids);
        if b.is_empty() {
            // Lights and cameras have no size: show a metre around them.
            for id in &ids {
                let at = self.posed().scene().world(*id).w_axis.truncate();
                b.include(at - Vec3::splat(0.5));
                b.include(at + Vec3::splat(0.5));
            }
        }
        self.camera.frame(&b);
        self.through_camera = false;
    }

    /// Puts the editor camera where the film camera is, turning around what
    /// that one looks at; without a film camera, shows everything.
    fn look_from_film_camera(&mut self) {
        let posed = self.posed();
        let bounds = posed.bounds(&[]);
        let Some((id, c)) = posed.render_camera().filter(|_| !bounds.is_empty()) else {
            return self.frame(false);
        };
        let world = posed.scene().world(id);
        let (eye, back) = (world.w_axis.truncate(), world.z_axis.truncate().normalize_or(Vec3::Z));
        let ray = Ray { origin: eye, dir: -back };
        let distance = pick(posed, ray).map_or_else(|| (bounds.center() - eye).length(), |h| h.distance);
        self.camera = OrbitCamera {
            target: ray.at(distance),
            yaw: back.x.atan2(back.z),
            pitch: back.y.clamp(-1.0, 1.0).asin(),
            distance: distance.max(0.1),
            fov_y_degrees: c.fov_y_degrees,
        };
    }

    /// Current viewport camera for a picture of the given aspect.
    pub fn view(&self, aspect: f32) -> View {
        match self.posed().render_camera() {
            Some((id, c)) if self.through_camera => View::new(self.posed().scene().world(id), c, aspect),
            // The free view shows the brightness of the film, but not its blur.
            film => {
                let mut view = self.camera.view(aspect);
                view.lens.exposure = film.map_or(0.0, |(_, c)| c.lens.exposure);
                view
            }
        }
    }

    /// Rotation of a node in degrees, stable while it is edited.
    pub fn euler(&self, id: NodeId, t: &Transform) -> Vec3 {
        match self.euler {
            Some((node, q, e)) if node == id && q == t.rotation => e,
            _ => t.euler_degrees(),
        }
    }

    pub fn set_euler(&mut self, id: NodeId, degrees: Vec3, key: u64) {
        let Some(n) = self.posed().scene().get(id) else { return };
        let mut to = n.transform;
        to.set_euler_degrees(degrees);
        self.euler = Some((id, to.rotation, degrees));
        self.edit_transforms("Rotate", &[(id, to)], &[Property::Rotation], key);
    }
}

/// What an added layer must hold so that the value is seen as `want`. `now` is
/// what the layer holds, and is part of what is seen.
fn offset(
    posed: &Project,
    id: TrackId,
    want: [f32; 4],
    now: Option<[f32; 4]>,
    weight: f32,
) -> Result<[f32; 4], String> {
    let seen = animation::read(posed, id).ok_or("this value is not there")?;
    if weight <= 0.0 {
        return Err("The chosen layer has no weight, so its keys would not be seen.".into());
    }
    match id.property {
        Property::Visible | Property::LookAt => Err("An added layer cannot hold this value.".into()),
        Property::Rotation | Property::Scale if weight != 1.0 => {
            Err("Turns and sizes need an added layer with the full weight 1.".into())
        }
        Property::Rotation => {
            let q = Quat::from_array;
            let now = now.map_or(Quat::IDENTITY, q);
            Ok((now * q(seen).inverse() * q(want)).normalize().to_array())
        }
        Property::Scale => {
            let now = now.unwrap_or([1.0, 1.0, 1.0, 0.0]);
            if seen[..3].contains(&0.0) {
                return Err("A size of 0 cannot be changed by an added layer.".into());
            }
            Ok(std::array::from_fn(|i| if i < 3 { now[i] * want[i] / seen[i] } else { 0.0 }))
        }
        _ => {
            let now = now.unwrap_or_default();
            Ok(std::array::from_fn(|i| now[i] + (want[i] - seen[i]) / weight))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new(name: &str) -> Fixture {
            let d = std::env::temp_dir().join(format!("kore-studio-app-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            Fixture(d)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn id(e: &Editor, name: &str) -> NodeId {
        e.project().scene().find_by_name(name).unwrap()
    }

    #[test]
    fn add_duplicate_delete_and_undo_all() {
        let f = Fixture::new("edit");
        let mut e = Editor::new(&f.0);
        let start = e.project().clone();
        e.add_from_library("Cube");
        e.add_from_library("Lamp");
        e.add_from_library("Camera");
        e.add_from_library("Group");
        let group = e.selection[0];
        e.reparent(id(&e, "Sphere"), Some(group));
        e.select(Some(group), false);
        e.duplicate_selected();
        assert_eq!(e.project().scene().len(), start.scene().len() + 4 + 2);
        let copy = id(&e, "Group copy");
        assert_eq!(e.selection, vec![copy]);
        assert_eq!(e.project().scene().get(copy).unwrap().children.len(), 1);
        e.delete_selected();
        assert!(e.selection.is_empty());
        while e.history().undo_label().is_some() {
            e.undo();
        }
        assert_eq!(*e.project(), start);
    }

    #[test]
    fn duplicating_siblings_keeps_their_order() {
        let f = Fixture::new("dup");
        let mut e = Editor::new(&f.0);
        e.selection = vec![id(&e, "Cube"), id(&e, "Sphere")];
        e.duplicate_selected();
        assert_eq!(e.selection.len(), 2);
        e.project().scene().validate().unwrap();
    }

    #[test]
    fn reparenting_keeps_the_world_place() {
        let f = Fixture::new("parent");
        let mut e = Editor::new(&f.0);
        let (cube, sphere) = (id(&e, "Cube"), id(&e, "Sphere"));
        let before = e.project().scene().world(sphere);
        e.reparent(sphere, Some(cube));
        assert_eq!(e.project().scene().get(sphere).unwrap().parent, Some(cube));
        assert!(e.project().scene().world(sphere).abs_diff_eq(before, 1e-5));
        let depth = e.history().undo_len();
        e.reparent(cube, Some(sphere)); // a cycle
        assert!(e.message.as_ref().unwrap().is_error);
        assert_eq!(e.history().undo_len(), depth);
    }

    #[test]
    fn save_reopen_and_do_not_overwrite_another_project() {
        let f = Fixture::new("save");
        let mut e = Editor::new(&f.0.join("data"));
        assert!(!e.save(), "no folder yet");
        e.add_from_library("Group");
        assert!(e.history().is_dirty());
        assert!(e.save_as(&f.0.join("film")));
        assert!(!e.history().is_dirty());
        let saved = e.project().clone();
        e.new_project();
        assert!(!e.save_as(&f.0.join("film")), "that folder is taken");
        assert_eq!(e.dir(), None);
        e.open(&f.0.join("film").join("project.kore"));
        assert_eq!(*e.project(), saved);
    }

    #[test]
    fn a_crash_leaves_recoverable_work() {
        let f = Fixture::new("crash");
        let film = f.0.join("film");
        let mut e = Editor::new(&f.0.join("data"));
        e.save_as(&film);
        e.add_from_library("Group");
        let work = e.project().clone();
        e.autosaver.flush(&e.project, e.history.state_id());
        drop(e); // no save

        let mut e = Editor::new(&f.0.join("data"));
        e.open(&film);
        assert!(e.recovery.is_some());
        e.recover();
        assert_eq!(*e.project(), work);
        assert!(e.history().is_dirty());
        e.save();
        e.open(&film);
        assert!(e.recovery.is_none());
        assert_eq!(*e.project(), work);
    }

    #[test]
    fn a_script_edit_is_one_undo_step_and_errors_change_nothing() {
        let f = Fixture::new("script");
        let mut e = Editor::new(&f.0);
        let start = e.project().clone();
        let text = e.script();
        let line = "\nfor i in range(5) { studio.object(\"Post \" + i, shape = \"cube\", at = [i, 0.5, -3]) }\n";
        e.apply_script(&(text.clone() + line)).unwrap();
        assert_eq!(e.project().scene().len(), start.scene().len() + 5);
        let changed = e.project().clone();
        assert!(e.apply_script(&(text + "\nstudio.objct(\"x\")")).unwrap_err().contains("did you mean 'object'?"));
        assert_eq!(*e.project(), changed);
        e.undo();
        assert_eq!(*e.project(), start);
    }

    #[test]
    fn a_project_opens_at_its_film_camera_and_selection_opens_parents() {
        let f = Fixture::new("look");
        let mut e = Editor::new(&f.0);
        let (id, _) = e.project().render_camera().unwrap();
        let film = e.project().scene().world(id);
        assert!((e.camera.eye() - film.w_axis.truncate()).length() < 1e-3);
        assert!(e.camera.world().abs_diff_eq(film, 1e-3));
        e.add_from_library("Group");
        let group = e.selection[0];
        let cube = self::id(&e, "Cube");
        e.reparent(cube, Some(group));
        e.closed.insert(group);
        e.select(Some(cube), false);
        assert!(!e.closed.contains(&group));
    }
    #[test]
    fn typed_angles_do_not_jump() {
        let f = Fixture::new("euler");
        let mut e = Editor::new(&f.0);
        let cube = id(&e, "Cube");
        for x in 0..200 {
            e.set_euler(cube, Vec3::new(x as f32, 30.0, 0.0), 1);
            let t = e.project().scene().get(cube).unwrap().transform;
            assert_eq!(e.euler(cube, &t), Vec3::new(x as f32, 30.0, 0.0));
        }
        assert_eq!(e.history().undo_len(), 1);
    }
}
