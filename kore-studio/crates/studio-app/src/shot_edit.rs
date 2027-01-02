//! Edits of what is in a shot: layers, effects, captions, backdrop; cards,
//! copies of shots and keys. No drawing here, so tests need no window.

use crate::editor::{Editor, KeySelection};
use killer_vm::content;
use std::sync::Arc;
use studio_core::animation::{self, KeyClipboard};
use studio_core::gizmo::top_level;
use studio_core::timeline::{self, Backdrop, Caption, Clip, Cut, Effect, Key, Play, Shot, Still, Target, Timeline};
use studio_core::{AssetId, Command, Material, NodeId, NodeKind};

/// Something in the current shot that has a bar on the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Layer(usize),
    Effect(usize),
    Caption(usize),
    /// An effect of the whole film: its times are film times.
    FilmEffect(usize),
}

/// The part of a bar that is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPart {
    Start,
    All,
    End,
}

/// Start and length of an item. For effects of the film in film time.
pub fn bar(t: &Timeline, shot: &Shot, item: Item) -> Option<(f32, f32)> {
    match item {
        Item::Layer(i) => shot.plays.get(i).map(|p| (p.at, p.length(shot.seconds))),
        Item::Caption(i) => shot.captions.get(i).map(|c| (c.at, c.length(shot.seconds))),
        Item::Effect(i) => shot.effects.get(i).map(|e| (e.start, e.seconds)),
        Item::FilmEffect(i) => t.effects.get(i).map(|e| (e.start, e.seconds)),
    }
}

/// A bar after its part was moved by `by` seconds.
pub fn dragged((at, length): (f32, f32), part: BarPart, by: f32, fps: Option<u32>) -> (f32, f32) {
    let least = fps.map_or(0.01, |f| 1.0 / f as f32);
    let end = at + length;
    match part {
        BarPart::All => (animation::moved_time(at, by, fps), length),
        BarPart::Start => {
            let at = animation::moved_time(at, by, fps).min((end - least).max(0.0));
            (at, end - at)
        }
        BarPart::End => (at, (animation::moved_time(end, by, fps) - at).max(least)),
    }
}

/// The shot with another start and length of an item (not of the film).
pub fn with_bar(shot: &Shot, item: Item, (at, length): (f32, f32), part: BarPart) -> Shot {
    let mut s = shot.clone();
    // Items that last to the end of the shot do so until their end is dragged.
    let new = |old: Option<f32>| if part == BarPart::End || old.is_some() { Some(length) } else { None };
    match item {
        Item::Layer(i) => {
            if let Some(p) = s.plays.get_mut(i) {
                if part == BarPart::Start {
                    // Cut at the start: what is still seen stays where it is.
                    p.from = (p.from + (at - p.at) * p.speed).max(0.0);
                }
                (p.at, p.seconds) = (at, new(p.seconds));
            }
        }
        Item::Caption(i) => {
            if let Some(c) = s.captions.get_mut(i) {
                (c.at, c.seconds) = (at, new(c.seconds));
            }
        }
        Item::Effect(i) => {
            if let Some(e) = s.effects.get_mut(i) {
                (e.start, e.seconds) = (at, length);
            }
        }
        Item::FilmEffect(_) => {}
    }
    s
}

/// Moves an entry one place; false at the ends.
fn shift<T>(list: &mut [T], i: usize, up: bool) -> bool {
    let to = if up { i.checked_add(1) } else { i.checked_sub(1) };
    match to {
        Some(to) if to < list.len() && i < list.len() => {
            list.swap(i, to);
            true
        }
        _ => false,
    }
}

impl Editor {
    /// Frames per second while times snap to frames.
    pub fn snap_fps(&self) -> Option<u32> {
        self.snap_frames.then(|| self.fps())
    }

    fn need_here(&mut self) -> Option<(crate::editor::Here, Shot)> {
        self.need_a_shot();
        let here = self.here()?;
        let shot = self.shot(&here.name)?.clone();
        Some((here, shot))
    }

    /// Changes the shot at the playhead as one undo step. Calls with one `key`
    /// join until the drag ends.
    pub fn change_shot(&mut self, label: &str, key: Option<u64>, change: impl FnOnce(&mut Shot)) -> bool {
        let Some((here, mut shot)) = self.need_here() else { return false };
        change(&mut shot);
        if self.shot(&here.name) == Some(&shot) {
            return true;
        }
        match key {
            Some(key) => {
                self.put_shot(label, &here.name, shot, key);
                true
            }
            None => self.run(label, Command::PutShot { name: here.name, to: Some(Box::new(shot)) }),
        }
    }

    /// Selects an item of the shot under the playhead.
    pub fn choose(&mut self, item: Option<Item>) {
        self.chosen = item.and_then(|i| Some((self.here()?.name, i)));
        if item.is_some() {
            self.keys = KeySelection::default();
        }
    }

    /// The chosen item, while its shot is shown and it exists.
    pub fn chosen_item(&self) -> Option<Item> {
        let (name, item) = self.chosen.as_ref()?;
        let here = self.here()?;
        bar(self.project().timeline(), self.shot(&here.name)?, *item)?;
        (*name == here.name || matches!(item, Item::FilmEffect(_))).then_some(*item)
    }

    pub fn remove_item(&mut self, item: Item) {
        match item {
            Item::FilmEffect(i) => {
                let mut all = self.project().timeline().effects.clone();
                if i < all.len() {
                    all.remove(i);
                    self.run("Remove effect", Command::SetEffects(all));
                }
            }
            Item::Layer(i) => drop(self.change_shot("Remove layer", None, |s| {
                if i < s.plays.len() {
                    s.plays.remove(i);
                }
            })),
            Item::Effect(i) => drop(self.change_shot("Remove effect", None, |s| {
                if i < s.effects.len() {
                    s.effects.remove(i);
                }
            })),
            Item::Caption(i) => drop(self.change_shot("Remove caption", None, |s| {
                if i < s.captions.len() {
                    s.captions.remove(i);
                }
            })),
        }
        self.chosen = None;
    }

    /// `up` is towards the top layer.
    pub fn move_item(&mut self, item: Item, up: bool) {
        let mut moved = false;
        self.change_shot("Change order", None, |s| {
            moved = match item {
                Item::Layer(i) => shift(&mut s.plays, i, up),
                Item::Effect(i) => shift(&mut s.effects, i, up),
                Item::Caption(i) => shift(&mut s.captions, i, up),
                Item::FilmEffect(_) => false,
            };
        });
        if moved {
            let to = |i: usize| if up { i + 1 } else { i - 1 };
            self.choose(Some(match item {
                Item::Layer(i) => Item::Layer(to(i)),
                Item::Effect(i) => Item::Effect(to(i)),
                Item::Caption(i) => Item::Caption(to(i)),
                item => item,
            }));
        }
    }

    // -------------------------------------------------------- layers

    /// Puts a clip on top of the shot; without a name a new, empty clip.
    pub fn add_layer(&mut self, clip: Option<&str>) {
        let Some((here, mut shot)) = self.need_here() else { return };
        let mut all = Vec::new();
        let name = match clip {
            Some(c) => c.to_string(),
            None => {
                let t = self.project().timeline();
                let name = animation::free_name(|n| t.clips.contains_key(n), &format!("{} layer", here.name));
                let empty = Clip { seconds: shot.seconds, ..Clip::default() };
                all.push(Command::PutClip { name: name.clone(), to: Some(Box::new(empty)) });
                name
            }
        };
        shot.plays.push(Play::new(name));
        let item = Item::Layer(shot.plays.len() - 1);
        all.push(Command::PutShot { name: here.name, to: Some(Box::new(shot)) });
        if self.run("Add layer", Command::Batch(all)) {
            self.choose(Some(item));
        }
    }

    // -------------------------------------------------------- effects

    /// Adds an effect of `killer/libs/effects.killer` to the shot, from the
    /// playhead on: at the selected object, or where the view looks.
    pub fn add_effect(&mut self, template: &str) {
        let all = match content::effect_templates() {
            Ok(all) => all,
            Err(e) => return self.fail(e.0.clone()),
        };
        let Some(found) = all.iter().find(|e| e.name == template) else {
            return self.fail(format!("There is no effect {template:?} in killer/libs/effects.killer"));
        };
        let follow = top_level(self.project().scene(), &self.selection).first().map(|n| n.0);
        let mut e = Effect { follow, ..found.clone() };
        if follow.is_none() {
            e.at[0] += self.camera.target.x;
            e.at[2] += self.camera.target.z;
        }
        let Some((here, shot)) = self.need_here() else { return };
        e.start = animation::moved_time(here.local, 0.0, self.snap_fps());
        e.seed = shot.effects.len() as u64 + 1;
        if self.change_shot("Add effect", None, |s| s.effects.push(e)) {
            self.choose(Some(Item::Effect(shot.effects.len())));
        }
    }

    pub fn effect(&self, item: Item) -> Option<&Effect> {
        match item {
            Item::Effect(i) => self.shot(&self.here()?.name)?.effects.get(i),
            Item::FilmEffect(i) => self.project().timeline().effects.get(i),
            _ => None,
        }
    }

    pub fn put_effect(&mut self, item: Item, e: Effect, key: u64) {
        match item {
            Item::Effect(i) => drop(self.change_shot("Edit effect", Some(key), |s| {
                if let Some(old) = s.effects.get_mut(i) {
                    *old = e;
                }
            })),
            Item::FilmEffect(i) => {
                let mut all = self.project().timeline().effects.clone();
                if let Some(old) = all.get_mut(i) {
                    *old = e;
                    self.run_merged("Edit effect", Command::SetEffects(all), key);
                }
            }
            _ => {}
        }
    }

    /// Lets an effect of the film follow the shot at the playhead, or back.
    pub fn change_effect_owner(&mut self, item: Item) {
        let Some(here) = self.here() else { return };
        let t = self.project().timeline();
        let (made, item) = match item {
            Item::FilmEffect(i) => {
                let n = t.shots.get(&here.name).map_or(0, |s| s.effects.len());
                (animation::effect_to_shot(t, i, here.cut), Item::Effect(n))
            }
            Item::Effect(i) => (animation::effect_to_film(t, i, here.cut), Item::FilmEffect(t.effects.len())),
            _ => return,
        };
        match made {
            Ok(c) => {
                if self.run("Effect belongs to", c) {
                    self.choose(Some(item));
                }
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    // -------------------------------------------------------- captions

    pub fn add_caption(&mut self, text: &str, style: &str) {
        let style = match content::caption_style(style) {
            Ok(s) => s,
            Err(e) => return self.fail(e.0),
        };
        let Some((here, shot)) = self.need_here() else { return };
        let at = animation::moved_time(here.local, 0.0, self.snap_fps());
        // Not longer than the shot; at its very end the whole shot is meant.
        let at = if at + 0.1 < shot.seconds { at } else { 0.0 };
        let seconds = Some((shot.seconds - at).min(3.0));
        let c = Caption { text: text.into(), at, seconds, ..Caption::default() }.styled(style);
        if self.change_shot("Add caption", None, |s| s.captions.push(c)) {
            self.choose(Some(Item::Caption(shot.captions.len())));
        }
    }

    /// Puts a card of `killer/cards` into the film, after the current shot or
    /// at the start.
    pub fn add_card(&mut self, kind: &str, line1: &str, line2: &str, at_start: bool) {
        let (name, shot) = match content::card(kind, line1, line2) {
            Ok(c) => c,
            Err(e) => return self.fail(e.0),
        };
        let cut = if at_start { 0 } else { self.here().map_or(0, |h| h.cut + 1) };
        self.insert_shot("Add card", &name, shot, cut);
    }

    fn insert_shot(&mut self, label: &str, name: &str, shot: Shot, cut: usize) {
        let t = self.project().timeline();
        let name = animation::free_name(|n| t.shots.contains_key(n), name);
        let mut cuts = t.cuts.clone();
        let cut = cut.min(cuts.len());
        cuts.insert(cut, Cut { shot: name.clone(), dissolve: 0.0 });
        let put = Command::PutShot { name, to: Some(Box::new(shot)) };
        if self.run(label, Command::Batch(vec![put, Command::SetCuts(cuts)])) {
            self.go_to_shot(cut);
        }
    }

    // -------------------------------------------------------- shots

    /// Playhead to the start of a shot, behind the dissolve into it.
    pub fn go_to_shot(&mut self, cut: usize) {
        let t = self.project().timeline();
        if let Some(c) = t.cuts.get(cut) {
            let start = t.starts()[cut] + c.dissolve;
            self.scrub(start);
            // The nearest frame may still lie in the shot before.
            if self.here().is_some_and(|h| h.cut < cut) {
                self.set_time(start);
            }
        }
    }

    /// A copy after the original. Both play the same clips.
    pub fn duplicate_shot(&mut self, cut: usize) {
        let t = self.project().timeline();
        let Some((name, shot)) = t.cuts.get(cut).and_then(|c| Some((c.shot.clone(), t.shots.get(&c.shot)?.clone())))
        else {
            return;
        };
        self.insert_shot("Duplicate shot", &format!("{name} copy"), shot, cut + 1);
    }

    /// Takes a shot out of the film but keeps it: a poster.
    pub fn take_out(&mut self, cut: usize) {
        let mut cuts = self.project().timeline().cuts.clone();
        if cut < cuts.len() {
            cuts.remove(cut);
            if let Some(first) = cuts.first_mut() {
                first.dissolve = 0.0;
            }
            self.run("Take out of the film", Command::SetCuts(cuts));
        }
    }

    /// Puts a kept shot into the film, after the one at the playhead.
    pub fn put_in(&mut self, name: &str) {
        let mut cuts = self.project().timeline().cuts.clone();
        let cut = self.here().map_or(0, |h| h.cut + 1).min(cuts.len());
        cuts.insert(cut, Cut { shot: name.into(), dissolve: 0.0 });
        if self.run("Put into the film", Command::SetCuts(cuts)) {
            self.go_to_shot(cut);
        }
    }

    pub fn delete_poster(&mut self, name: &str) {
        let audio = self.project().timeline().audio.with_shot(name, None);
        let all = vec![Command::SetAudio(Box::new(audio)), Command::PutShot { name: name.into(), to: None }];
        self.run("Remove poster", Command::Batch(all));
    }

    /// The moment at the playhead as a poster of its own: a copy of the shot
    /// that the film does not use.
    pub fn make_poster(&mut self) {
        let Some((here, mut shot)) = self.need_here() else { return };
        let (width, height) = {
            let s = self.project().settings();
            (s.width, s.height)
        };
        shot.picture = Some(Still { width, height, at: here.local });
        let t = self.project().timeline();
        let name = animation::free_name(|n| t.shots.contains_key(n), &format!("{} poster", here.name));
        if self.run("Make poster", Command::PutShot { name: name.clone(), to: Some(Box::new(shot)) }) {
            self.say(format!("Poster {name:?} is on the Shots tab"));
        }
    }

    pub fn move_shot(&mut self, from: usize, to: usize) {
        let mut cuts = self.project().timeline().cuts.clone();
        if from == to || from >= cuts.len() || to >= cuts.len() {
            return;
        }
        let c = cuts.remove(from);
        cuts.insert(to, c);
        // Nothing comes before the first shot.
        cuts[0].dissolve = 0.0;
        if self.run("Move shot", Command::SetCuts(cuts)) {
            self.go_to_shot(to);
        }
    }

    /// Takes backdrop and light of a sky in `killer/libs/skies.killer`.
    pub fn set_sky(&mut self, name: &str) {
        match content::skies() {
            Ok(all) => match all.get(name) {
                Some(sky) => drop(self.change_shot("Sky", None, |s| {
                    (s.backdrop, s.world_light) = (sky.backdrop, sky.world_light);
                })),
                None => self.fail(format!("There is no sky {name:?} in killer/libs/skies.killer")),
            },
            Err(e) => self.fail(e.0.clone()),
        }
    }

    /// Takes backdrop and light of a set (`killer/sets`), without its objects.
    pub fn set_environment(&mut self, name: &str) {
        let set = killer_vm::backdrop_scene(name);
        let look = studio_import::set_look(&set);
        self.change_shot("Environment", None, |s| (s.backdrop, s.world_light) = (Some(look.0), Some(look.1)));
    }

    /// The backdrop the shot has now: its own, or that of the film.
    pub fn backdrop_here(&self) -> Backdrop {
        let own = self.here().and_then(|h| self.shot(&h.name)?.backdrop);
        own.unwrap_or_else(|| self.project().settings().background.into())
    }

    // -------------------------------------------------------- keys

    /// Copies the chosen keys. Gives them as Killer text for the clipboard.
    pub fn copy_keys(&mut self) -> Option<String> {
        if self.keys.keys.is_empty() {
            return None;
        }
        match animation::copy_keys(self.project().timeline(), &self.keys.clip, &self.keys.keys) {
            Ok(c) => {
                let clip = Clip { seconds: 1.0, tracks: c.tracks.iter().cloned().collect() };
                self.say(format!("{} keys copied", c.count()));
                self.clipboard = c;
                Some(killer_vm::timeline::tracks_text(&clip))
            }
            Err(e) => {
                self.fail(e.to_string());
                None
            }
        }
    }

    /// Sets the copied keys from the playhead on: for the selected object when
    /// the keys belong to one, else for the ones they came from.
    pub fn paste_keys(&mut self) {
        if self.clipboard.tracks.is_empty() {
            return self.say("Copy some keys first.");
        }
        let keys = self.keys_for_selection();
        let Some((here, mut shot)) = self.need_here() else { return };
        let t = self.project().shared_timeline();
        let local_time = |name: &str| {
            let p = shot.plays.iter().find(|p| p.clip == name)?;
            Some((p.from + (here.local - p.at) * p.speed).max(0.0))
        };
        let layer = match self.chosen_item() {
            Some(Item::Layer(i)) => shot.plays.get(i).map(|p| p.clip.clone()),
            _ => None,
        };
        let own = animation::keys_clip(&here.name);
        let wanted = [layer, Some(self.keys.clip.clone()), Some(own.clone())];
        let found = wanted.into_iter().flatten().find_map(|n| local_time(&n).map(|time| (n, time)));
        let mut all = Vec::new();
        let mut then = (*t).clone();
        let (clip, time) = found.unwrap_or_else(|| {
            let name = animation::free_name(|n| t.clips.contains_key(n), &own);
            let empty = Clip { seconds: shot.seconds, ..Clip::default() };
            then.clips.insert(name.clone(), empty.clone());
            shot.plays.push(Play::new(&name));
            all.push(Command::PutClip { name: name.clone(), to: Some(Box::new(empty)) });
            all.push(Command::PutShot { name: here.name.clone(), to: Some(Box::new(shot.clone())) });
            (name, here.local)
        });
        match animation::paste_keys(&then, &clip, time, &keys, self.snap_fps()) {
            Ok((c, chosen)) => {
                all.push(c);
                if self.run("Paste keys", Command::Batch(all)) {
                    self.keys = KeySelection { clip, keys: chosen };
                }
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    fn keys_for_selection(&self) -> KeyClipboard {
        let [node] = self.selection.as_slice() else { return self.clipboard.clone() };
        let of_material =
            matches!(self.clipboard.tracks.first(), Some((id, _)) if matches!(id.target, Target::Material(_)));
        let to = match self.project().scene().get(*node).map(|n| n.kind) {
            Some(NodeKind::Mesh { material: AssetId(m), .. }) if of_material => Target::Material(m),
            _ => Target::Node(node.0),
        };
        self.clipboard.retargeted(to)
    }

    /// Moves the chosen keys to the nearest frames.
    pub fn snap_keys(&mut self) {
        let fps = Some(self.fps());
        match animation::move_keys(self.project().timeline(), &self.keys.clip, &self.keys.keys, 0.0, fps) {
            Ok(c) => {
                let on_frames: Vec<_> =
                    self.keys.keys.iter().map(|(id, t)| (*id, animation::moved_time(*t, 0.0, fps))).collect();
                let keys = KeySelection { clip: self.keys.clip.clone(), keys: on_frames };
                if self.run("Keys to frames", c) {
                    self.keys = keys;
                }
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    // -------------------------------------------------------- Add menu

    /// Names of the entries of `killer/libs/primitives.killer`, in its order.
    pub fn library_names(&self) -> Result<Vec<&'static str>, String> {
        let all = content::primitives().map_err(|e| e.0)?;
        Ok(all.nodes.iter().filter(|n| n.parent.is_none()).map(|n| n.name.as_str()).collect())
    }

    /// Adds an entry with everything below it to the scene and selects it.
    pub fn add_from_library(&mut self, name: &str) {
        match self.library_entry(name) {
            Ok((command, id)) => {
                if self.run(&format!("Add {name}"), command) {
                    self.selection = vec![id];
                }
            }
            Err(e) => self.fail(e),
        }
    }

    fn library_entry(&self, name: &str) -> Result<(Command, NodeId), String> {
        use studio_core::glam::Vec3;
        use studio_core::{Node, Subtree, Transform};
        let all = content::primitives().map_err(|e| e.0)?;
        let top = all.nodes.iter().find(|n| n.parent.is_none() && n.name == name);
        let top = top.ok_or_else(|| format!("There is no {name:?} in killer/libs/primitives.killer"))?;
        let (scene, mut asset) = (self.project().scene(), self.project().next_asset_id().0);
        let mut commands = Vec::new();
        let mut assets = std::collections::BTreeMap::new();
        let mut ids = std::collections::BTreeMap::new();
        let mut nodes: Vec<(NodeId, Node)> = Vec::new();
        // Parents come first in a stage.
        for n in &all.nodes {
            let parent = n.parent.and_then(|p| ids.get(&p).copied());
            if n.id != top.id && parent.is_none() {
                continue;
            }
            let id = NodeId(scene.next_id().0 + nodes.len() as u64);
            ids.insert(n.id, id);
            let mut kind = studio_killer::node_kind(&n.kind);
            if let NodeKind::Mesh { mesh, material } = &mut kind {
                for (used, is_mesh) in [(mesh, true), (material, false)] {
                    let made = *assets.entry(used.0).or_insert_with(|| {
                        asset += 1;
                        asset - 1
                    });
                    let to = AssetId(made);
                    if is_mesh {
                        let m = all.meshes.iter().find(|m| m.id == used.0).ok_or("a mesh is missing")?;
                        let m = studio_killer::mesh(m, None).map_err(|e| e.0)?;
                        commands.push(Command::PutMesh { id: to, to: Some(Arc::new(m)) });
                    } else {
                        let m = all.materials.iter().find(|m| m.id == used.0).ok_or("a material is missing")?;
                        commands.push(Command::PutMaterial { id: to, to: Some(studio_killer::material(m)) });
                    }
                    *used = to;
                }
            }
            let mut node = Node::new(&n.name, kind).with_transform(studio_killer::transform(n));
            node.visible = n.visible;
            node.parent = parent;
            if let Some((_, above)) = parent.and_then(|p| nodes.iter_mut().find(|(i, _)| *i == p)) {
                above.children.push(id);
            }
            nodes.push((id, node));
        }
        let (root, node) = nodes.first_mut().ok_or("the entry is empty")?;
        let target = self.camera.target;
        match &mut node.kind {
            NodeKind::Camera(c) => {
                c.fov_y_degrees = self.camera.fov_y_degrees;
                node.transform = Transform::looking_at(self.camera.eye(), target);
            }
            NodeKind::Light(_) => node.transform.translation += target,
            _ => node.transform.translation += Vec3::new(target.x, 0.0, target.z),
        }
        let root = *root;
        let index = scene.roots().len();
        commands.push(Command::Insert { parent: None, index, tree: Subtree { root, nodes } });
        Ok((Command::Batch(commands), root))
    }

    /// Gives a material the surface `name` of `killer/libs/materials.killer`; its colour stays.
    pub fn set_surface(&mut self, id: AssetId, name: &str) {
        let Some(old) = self.posed().materials().get(&id).cloned() else { return };
        match studio_killer::film::surface(name, &old.name, old.color) {
            Ok(new) => {
                let changes = animation::material_changes(&old, &new);
                let values: Vec<_> = changes.into_iter().map(|(p, v)| (animation::on_material(id, p), v)).collect();
                self.end_drag();
                self.set_pattern(id, new.pattern);
                self.edit_values("Surface", &values, u64::MAX - 1);
                self.end_drag();
            }
            Err(e) => self.fail(e.0),
        }
    }

    /// Patterns have no steps in between, so they are not animated. Merges with an edit of the surface.
    pub fn set_pattern(&mut self, id: AssetId, pattern: u8) {
        let Some(own) = self.project().materials().get(&id).filter(|m| m.pattern != pattern).cloned() else { return };
        // A pattern without detail would hardly show.
        let detail = if own.detail == 0.0 { 0.8 } else { own.detail };
        let to = Some(Material { pattern, detail, ..own });
        // A batch, like the edit it has to merge with.
        self.run_merged("Surface", Command::Batch(vec![Command::PutMaterial { id, to }]), u64::MAX - 1);
    }
}

/// Time of a key in a layer that is chosen for new keys, and what it holds now.
pub(crate) fn in_layer(
    t: &Timeline,
    shot: &Shot,
    layer: usize,
    local: f32,
    id: timeline::TrackId,
) -> Option<(f32, Option<[f32; 4]>)> {
    let p = shot.plays.get(layer)?;
    let c = t.clips.get(&p.clip)?;
    let time = (p.from + (local - p.at) * p.speed).max(0.0);
    let time = if p.looped { time % c.seconds.max(1e-3) } else { time };
    Some((time, c.tracks.get(&id).and_then(|k: &Vec<Key>| timeline::sample(id.property, k, time))))
}
