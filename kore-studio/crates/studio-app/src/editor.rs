//! Editor state and actions.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use studio_core::gizmo::{top_level, Mode};
use studio_core::glam::{Quat, Vec3};
use studio_core::pick::pick;
use studio_core::view::{OrbitCamera, Ray, View};
use studio_core::{
    AssetId, CameraData, Command, History, Light, LightKind, Material, MeshAsset, MeshSource, Node, NodeId, NodeKind,
    Primitive, Project, Subtree, Transform,
};
use studio_project::{Autosaver, ContainerStore, ProjectStore};

const AUTOSAVE_EVERY: Duration = Duration::from_secs(10);

pub struct Message {
    pub text: String,
    pub is_error: bool,
}

pub struct Editor {
    project: Project,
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

    // ------------------------------------------------------------ edits

    pub fn run(&mut self, label: &str, cmd: Command) -> bool {
        match self.history.run(&mut self.project, label, cmd) {
            Ok(()) => {
                self.prune_selection();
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
    }

    pub fn end_drag(&mut self) {
        self.history.seal();
    }

    pub fn undo(&mut self) {
        if let Some(l) = self.history.undo(&mut self.project) {
            self.prune_selection();
            self.say(format!("Undo: {l}"));
        }
    }

    pub fn redo(&mut self) {
        if let Some(l) = self.history.redo(&mut self.project) {
            self.prune_selection();
            self.say(format!("Redo: {l}"));
        }
    }

    fn prune_selection(&mut self) {
        self.selection.retain(|id| self.project.scene().contains(*id));
    }

    /// `add` keeps the current selection and toggles `id`.
    pub fn select(&mut self, id: Option<NodeId>, add: bool) {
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
    fn add(&mut self, node: Node, mut assets: Vec<Command>) {
        let id = self.project.scene().next_id();
        let label = format!("Add {}", node.name);
        let index = self.project.scene().roots().len();
        assets.push(Command::Insert { parent: None, index, tree: Subtree::single(id, node) });
        if self.run(&label, Command::Batch(assets)) {
            self.selection = vec![id];
        }
    }

    pub fn add_primitive(&mut self, p: Primitive) {
        let mesh = self.project.next_asset_id();
        let material = AssetId(mesh.0 + 1);
        let asset = MeshAsset::primitive(p);
        let height = -asset.aabb.min.y;
        let assets = vec![
            Command::PutMesh { id: mesh, to: Some(Arc::new(asset)) },
            Command::PutMaterial { id: material, to: Some(Material { name: p.name().into(), ..Material::default() }) },
        ];
        // Stands on the ground under the view's centre.
        let at = Vec3::new(self.camera.target.x, height, self.camera.target.z);
        let node = Node::new(p.name(), NodeKind::Mesh { mesh, material }).with_transform(Transform::at(at));
        self.add(node, assets);
    }

    pub fn add_light(&mut self, kind: LightKind) {
        let t = self.camera.target;
        let (name, light) = match kind {
            LightKind::Directional => ("Sun", Light::default()),
            LightKind::Point => ("Lamp", Light { kind, intensity: 3.0, casts_shadow: false, ..Light::default() }),
        };
        let transform = Transform::looking_at(t + Vec3::new(2.0, 4.0, 2.0), t);
        self.add(Node::new(name, NodeKind::Light(light)).with_transform(transform), Vec::new());
    }

    /// Places a camera where the viewport looks from.
    pub fn add_camera(&mut self) {
        let transform = Transform::looking_at(self.camera.eye(), self.camera.target);
        let data = CameraData { fov_y_degrees: self.camera.fov_y_degrees, ..CameraData::default() };
        self.add(Node::new("Camera", NodeKind::Camera(data)).with_transform(transform), Vec::new());
    }

    pub fn add_group(&mut self) {
        self.add(Node::new("Group", NodeKind::Group), Vec::new());
    }

    pub fn delete_selected(&mut self) {
        let ids = top_level(self.project.scene(), &self.selection);
        if !ids.is_empty() {
            self.run("Delete", Command::Batch(ids.into_iter().map(|node| Command::Remove { node }).collect()));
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
        let mut b = self.project.bounds(&ids);
        if b.is_empty() {
            // Lights and cameras have no size: show a metre around them.
            for id in &ids {
                let at = self.project.scene().world(*id).w_axis.truncate();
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
        let bounds = self.project.bounds(&[]);
        let Some((id, c)) = self.project.render_camera().filter(|_| !bounds.is_empty()) else {
            return self.frame(false);
        };
        let world = self.project.scene().world(id);
        let (eye, back) = (world.w_axis.truncate(), world.z_axis.truncate().normalize_or(Vec3::Z));
        let ray = Ray { origin: eye, dir: -back };
        let distance = pick(&self.project, ray).map_or_else(|| (bounds.center() - eye).length(), |h| h.distance);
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
        match self.project.render_camera() {
            Some((id, c)) if self.through_camera => View::new(self.project.scene().world(id), c, aspect),
            _ => self.camera.view(aspect),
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
        let Some(n) = self.project.scene().get(id) else { return };
        let mut to = n.transform;
        to.set_euler_degrees(degrees);
        self.euler = Some((id, to.rotation, degrees));
        self.run_merged("Rotate", Command::SetTransform { node: id, to }, key);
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
        e.add_primitive(Primitive::DEFAULT_CUBE);
        e.add_light(LightKind::Point);
        e.add_camera();
        e.add_group();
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
        e.add_group();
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
        e.add_group();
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
        e.add_group();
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
