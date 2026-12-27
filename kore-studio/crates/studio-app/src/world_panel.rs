//! The World tab: ground, sky and weather, props, physics.
//!
//! Every change is one [`Command`] on the recipe, so undo, saving and the Killer
//! script see it like any other edit.

use crate::editor::Editor;
use crate::theme::MUTED;
use eframe::egui::{self, ComboBox, DragValue, RichText, Slider};
use killer_vm::content;
use std::ops::RangeInclusive;
use std::sync::Arc;
use studio_core::animation::{self, free_name};
use studio_core::timeline::{Clip, Play};
use studio_core::world::*;
use studio_core::{
    AssetId, Command, MeshAsset, MeshSource, Node, NodeId, NodeKind, Primitive, Project, Subtree, Transform,
};

/// Name of the simulation the panel makes.
const SIMULATION: &str = "Physics";

fn key(name: &str) -> u64 {
    egui::Id::unique(("world", name)).value()
}

fn edit(e: &mut Editor, label: &str, to: WorldDef) {
    if to != *e.project().world() {
        e.run_merged(label, Command::SetWorld(Box::new(to)), key(label));
    }
}

/// A single step that later edits do not join.
fn step(e: &mut Editor, label: &str, change: impl FnOnce(&mut WorldDef)) -> bool {
    let mut w = e.project().world().clone();
    change(&mut w);
    e.run(label, Command::SetWorld(Box::new(w)))
}

pub fn show(ui: &mut egui::Ui, e: &mut Editor) {
    type Column = (&'static str, f32, fn(&mut egui::Ui, &mut Editor));
    let columns: [Column; 4] =
        [("ground", 290.0, ground), ("sky", 270.0, sky), ("props", 330.0, props), ("physics", 320.0, physics)];
    egui::ScrollArea::horizontal().id_salt("world").auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            for (name, width, column) in columns {
                ui.allocate_ui_with_layout(
                    egui::vec2(width, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let area = egui::ScrollArea::vertical().id_salt(name).auto_shrink([false, false]);
                        area.show(ui, |ui| column(ui, e));
                    },
                );
                ui.separator();
            }
        });
    });
}

fn fields(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([8.0, 4.0]).show(ui, add);
}

fn slider(ui: &mut egui::Ui, label: &str, v: &mut f32, range: RangeInclusive<f32>) {
    ui.label(label);
    ui.add(Slider::new(v, range).clamping(egui::SliderClamping::Edits));
    ui.end_row();
}

fn count(ui: &mut egui::Ui, label: &str, v: &mut u32, range: RangeInclusive<u32>) {
    ui.label(label);
    ui.add(DragValue::new(v).range(range).clamp_existing_to_range(false));
    ui.end_row();
}

fn range(ui: &mut egui::Ui, label: &str, v: &mut [f32; 2], within: RangeInclusive<f32>) {
    ui.label(label);
    ui.horizontal(|ui| {
        for x in v {
            ui.add(DragValue::new(x).speed(0.1).range(within.clone()).clamp_existing_to_range(false));
        }
    });
    ui.end_row();
}

/// A list of names; gives the one that was clicked.
fn choose(ui: &mut egui::Ui, id: &str, shown: &str, names: &[String]) -> Option<String> {
    let mut chosen = None;
    ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
        for n in names {
            if ui.selectable_label(n == shown, n).clicked() {
                chosen = Some(n.clone());
            }
        }
    });
    chosen
}

// ------------------------------------------------------------ ground

pub fn set_terrain(e: &mut Editor, recipe: &str) -> bool {
    match content::terrain(recipe) {
        Ok(t) => step(e, "Set ground", |w| w.terrain = Some(Terrain { name: "Ground".into(), ..t })),
        Err(error) => {
            e.fail(error.0);
            false
        }
    }
}

fn ground(ui: &mut egui::Ui, e: &mut Editor) {
    ui.horizontal(|ui| {
        ui.strong("Ground");
        if let Some(name) = choose(ui, "recipe", "From recipe...", &content::names("terrains", "")) {
            set_terrain(e, &name);
        }
        if e.project().world().terrain.is_some() && ui.button("Remove").clicked() {
            step(e, "Remove ground", |w| w.terrain = None);
        }
    });
    let mut w = e.project().world().clone();
    let at = e.camera.target;
    let Some(t) = &mut w.terrain else {
        ui.label(RichText::new("No terrain. Choose a recipe.").color(MUTED));
        return;
    };
    fields(ui, "ground fields", |ui| {
        count(ui, "Seed", &mut t.seed, 0..=u32::MAX);
        slider(ui, "Size", &mut t.size, 20.0..=1000.0);
        let mut chunks = t.cells / CHUNK;
        count(ui, "Detail", &mut chunks, 1..=16);
        t.cells = chunks * CHUNK;
        slider(ui, "Height", &mut t.height, 0.0..=120.0);
        slider(ui, "Base", &mut t.base, -50.0..=50.0);
        slider(ui, "Width of hills", &mut t.scale, 5.0..=300.0);
        count(ui, "Octaves", &mut t.octaves, 1..=10);
        slider(ui, "Roughness", &mut t.gain, 0.0..=0.8);
        ui.label("Shape");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut t.noise, Noise::Fbm, "Hills");
            ui.selectable_value(&mut t.noise, Noise::Ridged, "Crests");
        });
        ui.end_row();
        for l in &mut t.layers {
            ui.label(&l.name);
            ui.horizontal(|ui| {
                let before = l.color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                let mut bytes = before;
                ui.color_edit_button_srgb(&mut bytes);
                if bytes != before {
                    l.color = bytes.map(|c| f32::from(c) / 255.0);
                }
                ui.add(DragValue::new(&mut l.slope[0]).range(0.0..=90.0).suffix("° up"));
            });
            ui.end_row();
        }
        let mut water = t.water.is_some();
        ui.checkbox(&mut water, "Water");
        if water {
            let own = t.water.get_or_insert(killer_vm::world::WATER);
            ui.add(DragValue::new(&mut own.level).speed(0.05).suffix(" m"));
        } else {
            t.water = None;
        }
        ui.end_row();
    });
    ui.horizontal(|ui| {
        if ui.button("Hill here").on_hover_text("At the middle of the view").clicked() {
            t.hills.push(Hill { at: [at.x, at.z], radius: 12.0, height: 4.0 });
        }
        if ui.button("Even place here").clicked() {
            t.flats.push(Flat { at: [at.x, at.z], radius: 6.0, blend: 6.0, level: 0.0 });
        }
    });
    let mut gone = None;
    for (i, h) in t.hills.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("Hill {}", i + 1));
            ui.add(DragValue::new(&mut h.radius).range(0.5..=500.0).speed(0.2).prefix("r "));
            ui.add(DragValue::new(&mut h.height).speed(0.1).prefix("h "));
            if ui.small_button("x").clicked() {
                gone = Some(i);
            }
        });
    }
    gone.map(|i| t.hills.remove(i));
    let mut gone = None;
    for (i, f) in t.flats.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("Even place {}", i + 1));
            ui.add(DragValue::new(&mut f.radius).range(0.0..=500.0).speed(0.2).prefix("r "));
            ui.add(DragValue::new(&mut f.level).speed(0.05).prefix("h "));
            if ui.small_button("x").clicked() {
                gone = Some(i);
            }
        });
    }
    gone.map(|i| t.flats.remove(i));
    edit(e, "Edit ground", w);
}

// ------------------------------------------------------------ sky and weather

pub fn set_sky(e: &mut Editor, preset: &str) -> bool {
    let found = content::world_presets().ok().and_then(|p| p.skies.iter().find(|s| s.preset == preset)).cloned();
    found.is_some_and(|s| step(e, "Set sky", |w| w.sky = Some(s)))
}

fn sky(ui: &mut egui::Ui, e: &mut Editor) {
    let presets = content::world_presets().cloned().unwrap_or_default();
    let mut w = e.project().world().clone();
    ui.horizontal(|ui| {
        ui.strong("Sky");
        let names: Vec<String> = presets.skies.iter().map(|s| s.preset.clone()).collect();
        let shown = w.sky.as_ref().map_or("None", |s| &s.preset);
        if let Some(name) = choose(ui, "sky", shown, &names) {
            set_sky(e, &name);
        }
        if w.sky.is_some() && ui.button("Remove").clicked() {
            step(e, "Remove sky", |w| w.sky = None);
        }
    });
    if w.sky != e.project().world().sky {
        return; // changed above
    }
    if let Some(s) = &mut w.sky {
        fields(ui, "sky fields", |ui| {
            slider(ui, "Sun height", &mut s.sun[0], -30.0..=90.0);
            slider(ui, "Direction", &mut s.sun[1], 0.0..=360.0);
            slider(ui, "Haze", &mut s.haze, 0.0..=1.0);
            ui.label("Fog");
            ui.add(Slider::new(&mut s.fog, 0.0..=0.1).logarithmic(true).smallest_positive(0.0005));
            ui.end_row();
            slider(ui, "Fog from", &mut s.fog_start, 0.0..=200.0);
            slider(ui, "Stars", &mut s.stars, 0.0..=2.0);
            slider(ui, "Brightness", &mut s.power, 0.0..=2.0);
        });
        ui.label(RichText::new("The first sun of the scene follows the sky.").color(MUTED).small());
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong("Weather");
        let names: Vec<String> = presets.weather.iter().map(|w| w.preset.clone()).collect();
        if let Some(name) = choose(ui, "weather", "Add...", &names) {
            w.weather.extend(presets.weather.iter().find(|w| w.preset == name).cloned());
        }
    });
    let mut gone = None;
    for (i, r) in w.weather.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(&r.preset);
            if ui.small_button("x").clicked() {
                gone = Some(i);
            }
        });
        fields(ui, &format!("weather {i}"), |ui| {
            count(ui, "Pieces", &mut r.count, 0..=20_000);
            slider(ui, "Fall m/s", &mut r.fall, 0.1..=20.0);
            range(ui, "Wind", &mut r.wind, -20.0..=20.0);
            let mut time = [r.start, r.seconds];
            range(ui, "Start, length", &mut time, 0.0..=600.0);
            [r.start, r.seconds] = time;
        });
    }
    gone.map(|i| w.weather.remove(i));
    edit(e, "Edit sky and weather", w);
}

// ------------------------------------------------------------ props

/// Sets a prop on the ground at the middle of the view.
pub fn place_prop(e: &mut Editor, prop: &str) -> bool {
    let at = e.camera.target;
    step(e, "Place prop", |w| {
        let name = free_name(|n| w.props.iter().any(|p| p.name == n), prop);
        w.props.push(PropPlace::new(name, prop, [at.x, at.z]));
    })
}

pub fn add_scatter(e: &mut Editor, prop: &str) -> bool {
    step(e, "Scatter props", |w| {
        let name = free_name(|n| w.scatters.iter().any(|s| s.name == n), &format!("{prop} field"));
        w.scatters.push(Scatter { spacing: 2.0, ..Scatter::new(name, prop) });
    })
}

fn props(ui: &mut egui::Ui, e: &mut Editor) {
    let names = content::names("props", "");
    ui.horizontal(|ui| {
        ui.strong("Props");
        if let Some(prop) = choose(ui, "place", "Place...", &names) {
            place_prop(e, &prop);
        }
        if let Some(prop) = choose(ui, "scatter", "Scatter...", &names) {
            add_scatter(e, &prop);
        }
    });
    let mut w = e.project().world().clone();
    let (terrain, at) = (w.terrain.clone(), e.camera.target);
    let mut gone = None;
    for (i, s) in w.scatters.iter_mut().enumerate() {
        let made = studio_world::scatter::places(terrain.as_ref(), s).len();
        ui.collapsing(format!("{} ({made})", s.name), |ui| {
            fields(ui, "scatter fields", |ui| {
                count(ui, "Seed", &mut s.seed, 0..=u32::MAX);
                ui.label("Per 100 m²");
                let mut density = s.density * 100.0;
                if ui.add(Slider::new(&mut density, 0.0..=50.0).logarithmic(true).smallest_positive(0.05)).changed() {
                    s.density = density / 100.0;
                }
                ui.end_row();
                slider(ui, "Distance", &mut s.spacing, 0.0..=20.0);
                range(ui, "Slope", &mut s.slope, 0.0..=90.0);
                range(ui, "Height", &mut s.level, -10_000.0..=10_000.0);
                range(ui, "Size", &mut s.scale, 0.05..=10.0);
                count(ui, "Shapes", &mut s.variants, 1..=16);
                slider(ui, "Lean", &mut s.lean, 0.0..=1.0);
            });
            ui.horizontal(|ui| {
                if ui.button("Keep free here").on_hover_text("A circle of 6 m at the middle of the view").clicked() {
                    s.avoid.push([at.x, at.z, 6.0]);
                }
                if ui.button("Remove").clicked() {
                    gone = Some(i);
                }
            });
        });
    }
    gone.map(|i| w.scatters.remove(i));
    let mut gone = None;
    for (i, p) in w.props.iter_mut().enumerate() {
        ui.push_id(("prop", i), |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(74.0));
                ui.add(DragValue::new(&mut p.at[0]).speed(0.05).prefix("x "));
                ui.add(DragValue::new(&mut p.at[1]).speed(0.05).prefix("z "));
                ui.add(DragValue::new(&mut p.turn).speed(0.5).suffix("°"));
                if ui.small_button("x").clicked() {
                    gone = Some(i);
                }
            });
            ui.horizontal(|ui| {
                ui.add(DragValue::new(&mut p.scale).speed(0.01).range(0.05..=20.0).prefix("size "));
                ui.add(DragValue::new(&mut p.variant).range(0..=999).prefix("shape "));
                ui.checkbox(&mut p.solid, "solid");
            });
        });
    }
    gone.map(|i| w.props.remove(i));
    edit(e, "Edit props", w);
}

// ------------------------------------------------------------ physics

/// Gives every selected object or group a body.
pub fn add_bodies(e: &mut Editor, kind: BodyKind) -> bool {
    let can = |p: &Project, id: NodeId| {
        matches!(p.scene().get(id).map(|n| n.kind), Some(NodeKind::Mesh { .. } | NodeKind::Group))
    };
    let nodes: Vec<NodeId> = e.selection.iter().copied().filter(|id| can(e.project(), *id)).collect();
    if nodes.is_empty() {
        e.fail("Select objects or groups first");
        return false;
    }
    step(e, "Add bodies", |w| {
        for n in nodes {
            w.bodies.entry(n.0).or_default().kind = kind;
        }
    })
}

/// Breaks the selected cube into pieces that rest until something hits them.
pub fn break_selected(e: &mut Editor, pieces: u32, seed: u32) -> bool {
    let p = e.project();
    let cube = e.selection.last().and_then(|id| {
        let n = p.scene().get(*id)?;
        let NodeKind::Mesh { mesh, material } = n.kind else { return None };
        let MeshSource::Primitive(Primitive::Cube { size }) = p.meshes().get(&mesh)?.source else { return None };
        n.children.is_empty().then(|| (*id, n.clone(), size, material))
    });
    let Some((id, node, size, material)) = cube else {
        e.fail("Select one cube first; it may be stretched to a wall");
        return false;
    };
    // The pieces are made at the final size: they have no scale of their own.
    let whole = node.transform.scale.abs() * size;
    let group = NodeId(p.scene().next_id().0);
    let index = p.scene().siblings(node.parent).ok().and_then(|s| s.iter().position(|c| *c == id)).unwrap_or(0);
    let first = p.next_asset_id().0;
    let mut commands = animation::forget_nodes(p, &[id]);
    commands.push(Command::Remove { node: id });
    let place = Transform { scale: studio_core::glam::Vec3::ONE, ..node.transform };
    let mut nodes = vec![(group, Node::new(&node.name, NodeKind::Group).with_transform(place))];
    let mut world = p.world().without_nodes(|n| n == id.0);
    for i in 0..pieces {
        let shape = Primitive::Piece { size: whole.to_array(), pieces, seed, piece: i };
        let mesh = AssetId(first + u64::from(i));
        let asset = MeshAsset { name: format!("{} piece {i}", node.name), ..MeshAsset::primitive(shape) };
        commands.push(Command::PutMesh { id: mesh, to: Some(Arc::new(asset)) });
        let own = NodeId(group.0 + 1 + u64::from(i));
        let mut n = Node::new(format!("Piece {i}"), NodeKind::Mesh { mesh, material });
        n.parent = Some(group);
        nodes[0].1.children.push(own);
        nodes.push((own, n));
        world.bodies.insert(own.0, Body { asleep: true, friction: 0.7, density: 900.0, ..Body::default() });
    }
    commands.push(Command::Insert { parent: node.parent, index, tree: Subtree { root: group, nodes } });
    commands.push(Command::SetWorld(Box::new(world)));
    let done = e.run("Break into pieces", Command::Batch(commands));
    if done {
        e.selection = vec![group];
        e.closed.insert(group);
    }
    done
}

/// Runs the simulation and writes its keys, as one undo step. Without one, it is
/// made and played by the shot under the playhead (or by all of a new film).
pub fn run_physics(e: &mut Editor) -> bool {
    let p = e.project();
    if p.world().bodies.is_empty() {
        e.fail("Nothing has a body yet");
        return false;
    }
    let mut commands = Vec::new();
    let mut after = p.clone();
    let mut push = |after: &mut Project, c: Command| -> Result<(), String> {
        c.clone().apply(after).map_err(|e| e.to_string())?;
        commands.push(c);
        Ok(())
    };
    let shot = e.here().map(|h| h.name);
    let made = (|| {
        if after.world().simulations.is_empty() {
            if after.timeline().cuts.is_empty() {
                let c = animation::first_shot(&after);
                push(&mut after, c)?;
            }
            let t = after.timeline();
            let shot = shot.unwrap_or_else(|| t.cuts[0].shot.clone());
            let name = free_name(|n| t.clips.contains_key(n), SIMULATION);
            let mut s = t.shots.get(&shot).cloned().ok_or("the shot is gone")?;
            // Below the other clips: keys set by hand win.
            s.plays.insert(0, Play::new(&name));
            let mut w = after.world().clone();
            w.simulations.insert(name.clone(), Simulation { seconds: s.seconds, ..Simulation::default() });
            let clip = Clip { seconds: s.seconds, ..Clip::default() };
            push(&mut after, Command::PutClip { name, to: Some(Box::new(clip)) })?;
            push(&mut after, Command::PutShot { name: shot, to: Some(Box::new(s)) })?;
            push(&mut after, Command::SetWorld(Box::new(w)))?;
        }
        // One that follows another comes after it.
        let all = &after.world().simulations;
        let mut names: Vec<String> = all.keys().cloned().collect();
        names.sort_by_key(|n| all[n].follow.as_ref().is_some_and(|f| all.contains_key(f)));
        let mut said = Vec::new();
        for name in names {
            let b = studio_world::bake(&after, &name)?;
            said.push(format!("{name}: {} bodies, {} keys", b.bodies, b.keys));
            push(&mut after, b.command())?;
        }
        Ok::<String, String>(said.join("; "))
    })();
    match made {
        Ok(said) => {
            let done = e.run("Run physics", Command::Batch(commands));
            if done {
                e.say(said);
            }
            done
        }
        Err(error) => {
            e.fail(error);
            false
        }
    }
}

fn physics(ui: &mut egui::Ui, e: &mut Editor) {
    ui.horizontal(|ui| {
        ui.strong("Physics");
        let bodies = e.project().world().bodies.len();
        ui.label(RichText::new(format!("{bodies} bodies")).color(MUTED));
        if ui.add_enabled(bodies > 0, egui::Button::new("Run")).on_hover_text("Writes the movement as keys").clicked() {
            run_physics(e);
        }
    });
    ui.horizontal(|ui| {
        ui.label("Selected:");
        for (label, kind) in [("Free", BodyKind::Free), ("Fixed", BodyKind::Fixed), ("Moved", BodyKind::Moved)] {
            if ui.button(label).clicked() {
                add_bodies(e, kind);
            }
        }
        if ui.button("Break").on_hover_text("Breaks a cube into 30 pieces").clicked() {
            break_selected(e, 30, 1);
        }
    });
    let mut w = e.project().world().clone();
    let chosen = e.selection.last().copied();
    let mut remove = false;
    if let Some(b) = chosen.and_then(|id| w.bodies.get_mut(&id.0)) {
        ui.horizontal(|ui| {
            let name = chosen.and_then(|id| e.project().scene().get(id)).map_or("", |n| &n.name);
            ui.strong(name);
            remove = ui.small_button("Remove body").clicked();
        });
        fields(ui, "body fields", |ui| {
            ui.label("Collider");
            ui.horizontal(|ui| {
                for (name, c) in COLLIDERS {
                    ui.selectable_value(&mut b.collider, c, name);
                }
            });
            ui.end_row();
            slider(ui, "Density", &mut b.density, 1.0..=8000.0);
            slider(ui, "Friction", &mut b.friction, 0.0..=1.5);
            slider(ui, "Bounce", &mut b.bounce, 0.0..=1.0);
            slider(ui, "Rolling drag", &mut b.rolling, 0.0..=0.2);
            ui.label("Speed");
            ui.horizontal(|ui| {
                for v in &mut b.velocity {
                    ui.add(DragValue::new(v).speed(0.05).max_decimals(2));
                }
            });
            ui.end_row();
            ui.checkbox(&mut b.asleep, "Rests until hit");
            ui.end_row();
        });
    } else {
        ui.label(RichText::new("Select something with a body to change it.").color(MUTED));
    }
    if remove {
        w = w.without_nodes(|n| chosen.is_some_and(|id| id.0 == n));
    }
    let clips: Vec<String> = e.project().timeline().clips.keys().cloned().collect();
    for (name, s) in &mut w.simulations {
        ui.separator();
        ui.label(RichText::new(name).strong());
        fields(ui, name, |ui| {
            slider(ui, "Seconds", &mut s.seconds, 0.1..=60.0);
            slider(ui, "Gravity", &mut s.gravity, 0.0..=30.0);
            ui.label("Moved by");
            ui.horizontal(|ui| {
                let shown = s.follow.clone().unwrap_or_else(|| "nothing".into());
                let others: Vec<String> = clips.iter().filter(|c| *c != name).cloned().collect();
                if let Some(c) = choose(ui, &format!("follow {name}"), &shown, &others) {
                    s.follow = Some(c);
                }
            });
            ui.end_row();
        });
    }
    edit(e, "Edit physics", w);
}
