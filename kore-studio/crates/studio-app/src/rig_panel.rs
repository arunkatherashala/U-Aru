//! Rigs in the window: list of bones, IK, poses, cycles and skins on the right,
//! bones drawn over the picture.

use crate::editor::Editor;
use crate::theme::{ACCENT, ERROR, MUTED};
use eframe::egui::{self, Color32, ComboBox, DragValue, Pos2, Rect, RichText, Slider, Stroke};
use std::borrow::Cow;
use std::sync::Arc;
use studio_core::animation::free_name;
use studio_core::glam::Vec3;
use studio_core::skeleton::{Pose, Rig, Weights};
use studio_core::timeline::{Play, Property};
use studio_core::view::View;
use studio_core::{Command, NodeId, Project};
use studio_import::killer::KillerScene;
use studio_render::{Renderer, SkinDraw};
use studio_rig::Solved;

const REST: &str = killer_vm::rigging::REST;

#[derive(Default)]
pub struct RigPanel {
    /// The rig shown when the selection is not part of one.
    rig: String,
    pub(crate) pose: String,
    new_pose: String,
    pub(crate) kind: String,
    /// Settings of the cycle, for this rig and kind.
    settings: Vec<(String, f32)>,
    settings_of: (String, String),
    /// Clip to copy to another rig.
    clip: String,
    /// How the IK chains ended, for one state and time of the project.
    solved: Vec<Solved>,
    solved_at: Option<(u64, u32)>,
}

fn key(name: &str, of: &str) -> u64 {
    egui::Id::unique(("rig", name, of)).value()
}

/// The rig that a node belongs to.
fn rig_of(p: &Project, node: NodeId) -> Option<&String> {
    p.rigs().iter().find(|(_, r)| r.nodes().any(|n| n == node.0)).map(|(name, _)| name)
}

impl RigPanel {
    pub fn show(&mut self, ui: &mut egui::Ui, e: &mut Editor) {
        egui::CollapsingHeader::new("Characters").default_open(true).show(ui, |ui| {
            if e.project().rigs().is_empty() {
                if ui.button("Add a person").on_hover_text("killer/rigs/biped.killer").clicked() {
                    add_biped(e);
                }
                return;
            }
            let selected = e.selection.last().and_then(|n| rig_of(e.project(), *n)).cloned();
            if let Some(name) = selected {
                self.rig = name;
            } else if !e.project().rigs().contains_key(&self.rig) {
                self.rig = e.project().rigs().keys().next().cloned().unwrap_or_default();
            }
            let Some(rig) = e.project().rigs().get(&self.rig).cloned() else { return };
            let height = (ui.available_height() * 0.55).max(160.0);
            egui::ScrollArea::vertical().id_salt("rig").max_height(height).show(ui, |ui| {
                self.head(ui, e);
                self.bones(ui, e, &rig);
                self.chains(ui, e, &rig);
                self.poses(ui, e, &rig);
                self.cycles(ui, e, &rig);
                self.skins(ui, e, &rig);
            });
        });
        ui.separator();
    }

    fn head(&mut self, ui: &mut egui::Ui, e: &mut Editor) {
        ui.horizontal(|ui| {
            let names: Vec<String> = e.project().rigs().keys().cloned().collect();
            let mut now = self.rig.clone();
            ComboBox::from_id_salt("rigs").selected_text(&now).show_ui(ui, |ui| {
                for n in names {
                    ui.selectable_value(&mut now, n.clone(), n);
                }
            });
            if now != self.rig {
                let root = e.project().rigs().get(&now).map(|r| NodeId(r.root));
                e.select(root, false);
                self.rig = now;
            }
            let mut shown = bones_shown(ui.ctx());
            if ui.checkbox(&mut shown, "Bones").on_hover_text("Draw the bones over the picture").changed() {
                ui.ctx().data_mut(|d| d.insert_temp(shown_id(), shown));
            }
            if ui.button("+").on_hover_text("Add a person").clicked() {
                add_biped(e);
            }
        });
    }

    fn bones(&mut self, ui: &mut egui::Ui, e: &mut Editor, rig: &Rig) {
        egui::CollapsingHeader::new(format!("{} bones", rig.bones.len())).show(ui, |ui| {
            let mut depth: Vec<usize> = Vec::new();
            for b in &rig.bones {
                let d = b.parent.map_or(0, |p| depth[p] + 1);
                depth.push(d);
                ui.horizontal(|ui| {
                    ui.add_space(8.0 * d.min(12) as f32);
                    let chosen = e.selection.contains(&NodeId(b.node));
                    let label = if b.limit.is_some() { format!("{} (limited)", b.name) } else { b.name.clone() };
                    if ui.selectable_label(chosen, label).clicked() {
                        e.select(Some(NodeId(b.node)), ui.input(|i| i.modifiers.ctrl || i.modifiers.shift));
                    }
                });
            }
        });
    }

    fn chains(&mut self, ui: &mut egui::Ui, e: &mut Editor, rig: &Arc<Rig>) {
        if rig.iks.is_empty() {
            return;
        }
        let now = (e.history().state_id(), e.time().to_bits());
        if self.solved_at != Some(now) {
            self.solved = studio_rig::solve(&mut e.posed().clone());
            self.solved_at = Some(now);
        }
        ui.strong("IK");
        for (i, k) in rig.iks.iter().enumerate() {
            ui.horizontal(|ui| {
                let target = NodeId(k.target);
                let hint = format!("{}: select the target", k.solver.name());
                if ui.selectable_label(e.selection.contains(&target), &k.name).on_hover_text(hint).clicked() {
                    e.select(Some(target), false);
                }
                let mut blend = k.blend;
                let slider = Slider::new(&mut blend, 0.0..=1.0).max_decimals(2);
                if ui.add(slider).on_hover_text("0: pose of the bones, 1: the target is met").changed() {
                    self.set_blend(e, i, blend);
                }
                let end = self.solved.iter().find(|s| s.rig == self.rig && s.ik == k.name);
                match end {
                    None => ui.label(RichText::new("off").color(MUTED)),
                    Some(s) if s.met => ui.label(RichText::new("met").color(MUTED)),
                    Some(s) => ui.colored_label(ERROR, format!("{:.2} short", s.missing)),
                };
            });
        }
    }

    pub(crate) fn set_blend(&self, e: &mut Editor, ik: usize, blend: f32) {
        self.change(e, "IK blend", &format!("blend {ik}"), |r| {
            if let Some(k) = r.iks.get_mut(ik) {
                k.blend = blend.clamp(0.0, 1.0);
            }
        });
    }

    fn change(&self, e: &mut Editor, label: &str, what: &str, change: impl FnOnce(&mut Rig)) {
        let Some(r) = e.project().rigs().get(&self.rig) else { return };
        let mut r = (**r).clone();
        change(&mut r);
        let c = Command::PutRig { name: self.rig.clone(), to: Some(Arc::new(r)) };
        e.run_merged(label, c, key(what, &self.rig));
    }

    fn poses(&mut self, ui: &mut egui::Ui, e: &mut Editor, rig: &Rig) {
        ui.strong("Poses");
        if self.pose != REST && !rig.poses.contains_key(&self.pose) {
            self.pose = REST.into();
        }
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("poses").width(90.0).selected_text(&self.pose).show_ui(ui, |ui| {
                for n in [REST].into_iter().chain(rig.poses.keys().map(String::as_str)) {
                    ui.selectable_value(&mut self.pose, n.to_string(), n);
                }
            });
            if ui.button("Take").on_hover_text("Put the bones in this pose").clicked() {
                self.take_pose(e, rig, false);
            }
            if ui.button("Key").on_hover_text("Set keys for this pose at the playhead").clicked() {
                self.take_pose(e, rig, true);
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_pose).hint_text("New pose").desired_width(90.0));
            let good = !self.new_pose.is_empty() && self.new_pose != REST;
            if ui.add_enabled(good, egui::Button::new("Store")).on_hover_text("Keep what is seen as a pose").clicked() {
                let (name, pose) = (std::mem::take(&mut self.new_pose), studio_rig::capture(e.posed(), rig));
                self.change(e, "Store pose", &format!("pose {name}"), |r| drop(r.poses.insert(name.clone(), pose)));
                e.end_drag();
                self.pose = name;
            }
        });
    }

    pub(crate) fn take_pose(&self, e: &mut Editor, rig: &Rig, as_keys: bool) {
        let none = Pose::new();
        let to = studio_rig::bend_scene(e.posed(), rig, rig.poses.get(&self.pose).unwrap_or(&none));
        let auto = e.auto_key;
        if as_keys {
            e.need_a_shot();
            e.auto_key = true;
        }
        e.end_drag();
        e.edit_transforms("Pose", &to, &[Property::Position, Property::Rotation], key("pose", &self.rig));
        e.end_drag();
        e.auto_key = auto;
    }

    fn cycles(&mut self, ui: &mut egui::Ui, e: &mut Editor, rig: &Rig) {
        let kinds = killer_vm::rigging::cycle_kinds();
        if !kinds.contains(&self.kind) {
            self.kind = if kinds.iter().any(|k| k == "walk") { "walk".into() } else { String::new() };
        }
        let of = (self.rig.clone(), self.kind.clone());
        if self.settings_of != of {
            // A rig without two feet has no cycles.
            self.settings = killer_vm::rigging::cycle_settings(rig, &self.kind).unwrap_or_default();
            self.settings_of = of;
        }
        if self.settings.is_empty() && self.kind.is_empty() {
            return;
        }
        ui.strong("Cycle");
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("cycles").width(90.0).selected_text(&self.kind).show_ui(ui, |ui| {
                for k in kinds {
                    ui.selectable_value(&mut self.kind, k.clone(), k);
                }
            });
            let ready = ui.add_enabled(!self.settings.is_empty(), egui::Button::new("Make clip"));
            if ready.on_hover_text("A looping clip, played in the shot at the playhead").clicked() {
                self.make_cycle(e, rig);
            }
        });
        egui::Grid::new("cycle settings").num_columns(4).show(ui, |ui| {
            for (i, (name, v)) in self.settings.iter_mut().enumerate() {
                ui.label(name.as_str());
                let speed = 0.01 * v.abs().max(0.1);
                ui.add(DragValue::new(v).speed(speed).max_decimals(3));
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    }

    pub(crate) fn make_cycle(&mut self, e: &mut Editor, rig: &Rig) {
        if self.settings_of != (self.rig.clone(), self.kind.clone()) {
            self.settings = Vec::new();
        }
        let clip = match killer_vm::rigging::cycle(rig, &self.kind, &self.settings) {
            Ok(c) => c,
            Err(error) => return e.fail(error.0),
        };
        e.need_a_shot();
        let t = e.project().timeline();
        let name = free_name(|n| t.clips.contains_key(n), &format!("{} {}", self.rig, self.kind));
        let mut all = vec![Command::PutClip { name: name.clone(), to: Some(Box::new(clip)) }];
        all.extend(played(e, &name, true));
        if e.run("Make cycle", Command::Batch(all)) {
            e.say(format!("Clip {name:?} made. Move the character itself with keys on its position."));
        }
    }

    fn skins(&mut self, ui: &mut egui::Ui, e: &mut Editor, rig: &Rig) {
        for (node, s) in &rig.skins {
            let Some(n) = e.project().scene().get(NodeId(*node)) else { continue };
            let mut s = s.clone();
            ui.strong(format!("Skin {}", n.name.replace('\n', " ")));
            let mut changed = ui
                .checkbox(&mut s.dual, "Keep thickness")
                .on_hover_text("Dual quaternions instead of linear blending")
                .changed();
            match &mut s.weights {
                Weights::Auto { falloff } => {
                    let slider = Slider::new(falloff, 0.5..=32.0).logarithmic(true).text("Sharp joints");
                    changed |= ui.add(slider).on_hover_text("Automatic weights").changed();
                }
                Weights::Stored(all) => {
                    drop(ui.label(RichText::new(format!("{} stored weights", all.len())).color(MUTED)))
                }
            }
            if changed {
                self.change(e, "Edit skin", &format!("skin {node}"), |r| drop(r.skins.insert(*node, s)));
            }
        }
        let others: Vec<String> = e.project().rigs().keys().filter(|n| **n != self.rig).cloned().collect();
        if others.is_empty() {
            return;
        }
        ui.strong("Copy a clip to another rig");
        ui.horizontal(|ui| {
            let clips: Vec<String> = e.project().timeline().clips.keys().cloned().collect();
            ComboBox::from_id_salt("clips").width(90.0).selected_text(&self.clip).show_ui(ui, |ui| {
                for c in clips {
                    ui.selectable_value(&mut self.clip, c.clone(), c);
                }
            });
            for to in others {
                if ui.button(format!("To {to}")).clicked() {
                    self.copy_clip(e, rig, &to);
                }
            }
        });
    }

    fn copy_clip(&self, e: &mut Editor, from: &Rig, to: &str) {
        let t = e.project().timeline();
        let (Some(clip), Some(rig)) = (t.clips.get(&self.clip), e.project().rigs().get(to)) else {
            return e.fail("Choose a clip first.");
        };
        let made = studio_rig::retarget(clip, from, rig);
        if made.clip.tracks.is_empty() {
            return e.fail(format!("Clip {:?} does not move {:?}.", self.clip, self.rig));
        }
        let looped = e
            .here()
            .and_then(|h| e.shot(&h.name))
            .is_some_and(|s| s.plays.iter().any(|p| p.clip == self.clip && p.looped));
        let name = free_name(|n| t.clips.contains_key(n), &format!("{to} {}", self.clip));
        let mut all = vec![Command::PutClip { name: name.clone(), to: Some(Box::new(made.clip)) }];
        all.extend(played(e, &name, looped));
        if e.run("Copy clip", Command::Batch(all)) && !made.skipped.is_empty() {
            e.say(format!("Copied as {name:?}, without: {}", made.skipped.join("; ")));
        }
    }
}

/// Plays a new clip in the shot at the playhead, below the clips that are there.
fn played(e: &Editor, clip: &str, looped: bool) -> Option<Command> {
    let name = e.here()?.name;
    let mut shot = e.shot(&name)?.clone();
    shot.plays.insert(0, Play { looped, ..Play::new(clip) });
    Some(Command::PutShot { name, to: Some(Box::new(shot)) })
}

/// Adds the person of the content folder.
pub fn add_biped(e: &mut Editor) {
    let made = killer_vm::content::text("rigs/biped.killer")
        .and_then(|text| killer_vm::run_killer_script(&text))
        .map_err(|e| e.0)
        .and_then(|plan| KillerScene::from(plan).import_movie(e.project()).map_err(|e| e.to_string()));
    match made {
        Ok(i) => {
            if e.run("Add person", i.command) {
                e.closed.insert(i.root);
                e.select(Some(i.root), false);
                e.frame(true);
            }
        }
        Err(error) => e.fail(format!("rigs/biped.killer: {error}")),
    }
}

// ------------------------------------------------------------ picture

fn shown_id() -> egui::Id {
    egui::Id::unique("bones shown")
}

fn bones_shown(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(shown_id())).unwrap_or(true)
}

/// Start and end of every visible bone on the screen.
fn lines(p: &Project, view: &View, picture: Rect) -> Vec<(NodeId, Pos2, Pos2)> {
    let at = |v: Vec3| {
        let uv = view.project(v)?;
        Some(picture.min + egui::vec2(uv.x * picture.width(), uv.y * picture.height()))
    };
    let bones = p.rigs().values().flat_map(|r| &r.bones);
    bones
        .filter_map(|b| {
            let m = p.scene().world(NodeId(b.node));
            let tail = if b.tail == [0.0; 3] { [0.0, 0.03, 0.0] } else { b.tail };
            Some((NodeId(b.node), at(m.w_axis.truncate())?, at(m.transform_point3(tail.into()))?))
        })
        .collect()
}

pub fn draw_bones(painter: &egui::Painter, e: &Editor, view: &View, picture: Rect) {
    if !bones_shown(painter.ctx()) {
        return;
    }
    let painter = painter.with_clip_rect(picture);
    for (id, a, b) in lines(e.posed(), view, picture) {
        let color =
            if e.selection.contains(&id) { ACCENT } else { Color32::from_rgba_unmultiplied(235, 240, 250, 170) };
        let along = b - a;
        let side = along.rot90().normalized() * (along.length() * 0.09).clamp(1.5, 7.0);
        let wide = a + along * 0.18;
        let shape = vec![a, wide + side, b, wide - side];
        painter.add(egui::Shape::convex_polygon(shape, color.gamma_multiply(0.25), Stroke::new(1.2, color)));
        painter.circle_filled(a, 2.5, color);
    }
}

/// The bone under the pointer.
pub fn bone_at(ctx: &egui::Context, e: &Editor, view: &View, picture: Rect, p: Pos2) -> Option<NodeId> {
    if !bones_shown(ctx) {
        return None;
    }
    let away = |(id, a, b): (NodeId, Pos2, Pos2)| {
        let along = b - a;
        let u = ((p - a).dot(along) / along.length_sq().max(1e-6)).clamp(0.0, 1.0);
        ((a + along * u).distance(p), id)
    };
    let all = lines(e.posed(), view, picture).into_iter().map(away);
    all.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|(d, _)| *d < 6.0).map(|(_, id)| id)
}

/// The project to draw: skins go to the graphics card where it can bend them.
pub fn prepare<'a>(renderer: &mut Renderer, p: &'a Project) -> Cow<'a, Project> {
    if p.rigs().is_empty() {
        return Cow::Borrowed(p);
    }
    if !renderer.can_bend() {
        return bent(p);
    }
    let mut p = p.clone();
    let draw = |b: studio_rig::Bent| SkinDraw { mesh: b.mesh, weights: b.weights, bones: b.bones, dual: b.dual };
    renderer.set_skins(studio_rig::bends(&mut p).into_iter().map(draw).collect());
    Cow::Owned(p)
}

/// The project with its skins bent, for picking.
pub fn bent(p: &Project) -> Cow<'_, Project> {
    if p.rigs().is_empty() {
        return Cow::Borrowed(p);
    }
    let mut p = p.clone();
    studio_rig::bend_meshes(&mut p);
    Cow::Owned(p)
}
