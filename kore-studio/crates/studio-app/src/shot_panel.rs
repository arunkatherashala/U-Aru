//! The "Shot" side of the right panel: layers, effects, captions, backdrop.

use crate::editor::Editor;
use crate::panels::{color, count, fields, key, slider, vector};
use crate::shot_edit::Item;
use crate::theme::{ACCENT, ERROR, MUTED};
use eframe::egui::{self, Color32, DragValue, RichText};
use killer_vm::content;
use studio_core::glam::Vec3;
use studio_core::timeline::{
    Backdrop, Caption, EffectKind, Entrance, Motion, Play, Shot, Still, WorldLight, ALIGNS, MOTIONS,
};
use studio_core::{NodeId, NodeKind};

/// Text that is typed for a new card.
#[derive(Default)]
pub struct ShotPanel {
    line1: String,
    line2: String,
}

/// Name of a library entry as people read it.
fn readable(name: &str) -> String {
    let name = name.replace('_', " ");
    let mut c = name.chars();
    c.next().map_or(String::new(), |first| first.to_uppercase().chain(c).collect())
}

/// Entries of a library, or what is wrong with its file.
fn library<T>(ui: &mut egui::Ui, loaded: Result<T, killer_vm::ScriptError>) -> Option<T> {
    match loaded {
        Ok(all) => Some(all),
        Err(e) => {
            ui.colored_label(ERROR, e.0);
            None
        }
    }
}

/// Seconds with a unit.
fn seconds(ui: &mut egui::Ui, label: &str, v: &mut f32, least: f32) -> bool {
    ui.label(label);
    let r = ui.add(DragValue::new(v).range(least..=3600.0).speed(0.02).max_decimals(3).suffix(" s"));
    ui.end_row();
    r.changed()
}

/// A time that may be left open.
fn open_end(ui: &mut egui::Ui, v: &mut Option<f32>, now: f32) {
    ui.label("Length");
    ui.horizontal(|ui| {
        let mut to_end = v.is_none();
        let mut value = v.unwrap_or(now);
        let field = DragValue::new(&mut value).range(0.0..=3600.0).speed(0.02).max_decimals(3).suffix(" s");
        if ui.add_enabled(!to_end, field).changed() {
            *v = Some(value);
        }
        if ui.checkbox(&mut to_end, "to the end").changed() {
            *v = if to_end { None } else { Some(now) };
        }
    });
    ui.end_row();
}

impl ShotPanel {
    pub fn show(&mut self, ui: &mut egui::Ui, e: &mut Editor) {
        ui.add_space(4.0);
        egui::ScrollArea::vertical().id_salt("shot").auto_shrink([false, false]).show(ui, |ui| {
            let Some(here) = e.here() else {
                ui.label(RichText::new("The film has no shots yet.").color(MUTED));
                if ui.button("Make the first shot").clicked() {
                    e.need_a_shot();
                }
                self.cards(ui, e);
                return;
            };
            let Some(shot) = e.shot(&here.name).cloned() else { return };
            ui.horizontal(|ui| {
                ui.strong(here.name.replace('\n', " "));
                let n = e.project().timeline().cuts.len();
                ui.label(RichText::new(format!("shot {} of {n}", here.cut + 1)).color(MUTED).small());
            });
            fields(ui, "shot length", |ui| {
                let id = key("shot stretch", here.cut as u64);
                let mut length = shot.seconds;
                if seconds(ui, "Length", &mut length, 0.05) {
                    e.put_shot("Shot length", &here.name, Shot { seconds: length, ..shot.clone() }, id);
                }
                let mut length = shot.seconds;
                if seconds(ui, "Stretch to", &mut length, 0.05) {
                    e.put_shot("Stretch shot", &here.name, shot.stretched(length), id ^ 1);
                }
            });
            let open = |title: &str| egui::CollapsingHeader::new(title.to_string()).default_open(true);
            open("Layers").show(ui, |ui| layers(ui, e, &shot));
            open("Effects").show(ui, |ui| effects(ui, e, &shot));
            open("Captions").show(ui, |ui| captions(ui, e, &shot));
            open("Backdrop").show(ui, |ui| backdrop(ui, e, &shot));
            open("Fades").show(ui, |ui| {
                fields(ui, "shot fades", |ui| {
                    for (i, name) in ["From black", "To black"].into_iter().enumerate() {
                        let mut v = [shot.fade_in, shot.fade_out][i];
                        if seconds(ui, name, &mut v, 0.0) {
                            let mut s = shot.clone();
                            *[&mut s.fade_in, &mut s.fade_out][i] = v.min(s.seconds);
                            e.put_shot("Fade", &here.name, s, key("shot fade", i as u64));
                        }
                    }
                });
            });
            egui::CollapsingHeader::new("Poster")
                .default_open(shot.picture.is_some())
                .show(ui, |ui| poster(ui, e, &shot, here.local));
            self.cards(ui, e);
        });
    }

    fn cards(&mut self, ui: &mut egui::Ui, e: &mut Editor) {
        egui::CollapsingHeader::new("Title and end cards").default_open(false).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.line1).hint_text("First line"));
            ui.add(egui::TextEdit::singleline(&mut self.line2).hint_text("Second line"));
            ui.horizontal_wrapped(|ui| {
                for kind in content::card_kinds() {
                    let hint = if kind == "title" { "At the start of the film" } else { "After this shot" };
                    if ui.button(readable(&kind)).on_hover_text(hint).clicked() {
                        e.add_card(&kind, &self.line1, &self.line2, kind == "title");
                    }
                }
            });
        });
    }
}

/// One line of a list: choose, move, remove. True when it is open below.
fn entry(ui: &mut egui::Ui, e: &mut Editor, item: Item, name: &str, muted: bool) -> bool {
    let chosen = e.chosen_item() == Some(item);
    ui.push_id(item, |ui| {
        // Buttons first, from the right: the name takes what is left, so that the panel keeps its width.
        let row = egui::vec2(ui.available_width(), 20.0);
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("x").on_hover_text("Remove (Del)").clicked() {
                e.remove_item(item);
            }
            if !matches!(item, Item::FilmEffect(_)) {
                if ui.small_button("v").on_hover_text("Towards the bottom").clicked() {
                    e.move_item(item, false);
                }
                if ui.small_button("^").on_hover_text("Towards the top").clicked() {
                    e.move_item(item, true);
                }
            }
            let mut text = RichText::new(name.replace('\n', " / "));
            if muted {
                text = text.color(MUTED);
            }
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                if ui.add(egui::Button::selectable(chosen, text).truncate()).clicked() {
                    e.choose(if chosen { None } else { Some(item) });
                }
            });
        });
    });
    e.chosen_item() == Some(item)
}

// ------------------------------------------------------------ layers

fn layers(ui: &mut egui::Ui, e: &mut Editor, shot: &Shot) {
    // As in a paint program: the top layer first.
    for i in (0..shot.plays.len()).rev() {
        let Some(p) = shot.plays.get(i) else { continue };
        let kind = if p.add { "  (added)" } else { "" };
        if entry(ui, e, Item::Layer(i), &format!("{}{kind}", p.clip), p.weight == 0.0) {
            layer_fields(ui, e, shot, i);
        }
    }
    let clips: Vec<String> = e.project().timeline().clips.keys().cloned().collect();
    ui.horizontal(|ui| {
        ui.menu_button("Add clip", |ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for name in &clips {
                    if ui.button(name.replace('\n', " ")).clicked() {
                        e.add_layer(Some(name));
                        ui.close();
                    }
                }
            });
        });
        let hint = "New keys go into the chosen layer";
        if ui.button("Add empty layer").on_hover_text(hint).clicked() {
            e.add_layer(None);
        }
    });
}

fn layer_fields(ui: &mut egui::Ui, e: &mut Editor, shot: &Shot, i: usize) {
    let Some(before) = shot.plays.get(i) else { return };
    let mut p: Play = before.clone();
    ui.indent("layer", |ui| {
        fields(ui, "layer", |ui| {
            slider(ui, "Weight", &mut p.weight, 0.0..=1.0);
            ui.label("Blend");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut p.add, false, "Replace").on_hover_text("Lies over the layers below");
                ui.selectable_value(&mut p.add, true, "Add").on_hover_text("Is added to the layers below");
            });
            ui.end_row();
            seconds(ui, "Start", &mut p.at, 0.0);
            open_end(ui, &mut p.seconds, before.length(shot.seconds));
            seconds(ui, "Clip from", &mut p.from, 0.0);
            ui.label("Speed");
            ui.add(DragValue::new(&mut p.speed).range(0.01..=100.0).speed(0.01).max_decimals(3).suffix(" x"));
            ui.end_row();
            seconds(ui, "Fade in", &mut p.fade_in, 0.0);
            seconds(ui, "Fade out", &mut p.fade_out, 0.0);
        });
        ui.checkbox(&mut p.looped, "Repeat the clip");
    });
    if p != *before {
        e.change_shot("Edit layer", Some(key("layer", i as u64)), |s| s.plays[i] = p);
    }
}

// ------------------------------------------------------------ effects

fn effects(ui: &mut egui::Ui, e: &mut Editor, shot: &Shot) {
    for (i, fx) in shot.effects.iter().enumerate().rev() {
        if entry(ui, e, Item::Effect(i), &fx.name, false) {
            effect_fields(ui, e, Item::Effect(i));
        }
    }
    let film: Vec<(usize, String)> = {
        let t = e.project().timeline();
        let start = e.time() - e.here().map_or(0.0, |h| h.local);
        let runs =
            |fx: &studio_core::timeline::Effect| fx.start < start + shot.seconds && fx.start + fx.seconds > start;
        t.effects.iter().enumerate().filter(|(_, fx)| runs(fx)).map(|(i, fx)| (i, fx.name.clone())).collect()
    };
    for (i, name) in film {
        if entry(ui, e, Item::FilmEffect(i), &format!("{name}  (film)"), true) {
            effect_fields(ui, e, Item::FilmEffect(i));
        }
    }
    ui.menu_button("Add effect", |ui| {
        let Some(all) = library(ui, content::effect_templates()) else { return };
        for t in all {
            if ui.button(&t.name).clicked() {
                e.add_effect(&t.name);
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("At the playhead, on the selected object or where the view looks");
}

fn effect_fields(ui: &mut egui::Ui, e: &mut Editor, item: Item) {
    let Some(before) = e.effect(item).cloned() else { return };
    let mut fx = before.clone();
    let mut owner = false;
    let nodes: Vec<(u64, String)> = {
        // The tops of the scene, the selection and what is used now.
        let scene = e.project().scene();
        let used = [fx.follow, if let EffectKind::Cape { hides, .. } = fx.kind { hides } else { None }];
        let mut ids: Vec<NodeId> = e.selection.clone();
        ids.extend(used.into_iter().flatten().map(NodeId));
        for r in scene.roots() {
            ids.push(*r);
            ids.extend(scene.get(*r).filter(|n| n.kind == NodeKind::Group).into_iter().flat_map(|n| &n.children));
        }
        let mut seen = std::collections::BTreeSet::new();
        ids.retain(|id| seen.insert(*id));
        ids.iter().filter_map(|id| Some((id.0, scene.get(*id)?.name.clone()))).collect()
    };
    let node_choice = |ui: &mut egui::Ui, salt: &str, none: &str, v: &mut Option<u64>| {
        let name = |id: Option<u64>| {
            id.and_then(|i| nodes.iter().find(|(n, _)| *n == i)).map_or(none.to_string(), |(_, n)| n.replace('\n', " "))
        };
        egui::ComboBox::from_id_salt(salt).selected_text(name(*v)).truncate().show_ui(ui, |ui| {
            for id in std::iter::once(None).chain(nodes.iter().map(|(id, _)| Some(*id))) {
                ui.selectable_value(v, id, name(id));
            }
        });
        ui.end_row();
    };
    ui.indent("effect", |ui| {
        ui.add(egui::TextEdit::singleline(&mut fx.name).desired_width(f32::INFINITY));
        fields(ui, "effect", |ui| {
            seconds(ui, "Start", &mut fx.start, 0.0);
            seconds(ui, "Length", &mut fx.seconds, 0.0);
            match &mut fx.kind {
                EffectKind::Particles { preset } => {
                    ui.label("Kind");
                    egui::ComboBox::from_id_salt("preset").selected_text(readable(preset)).show_ui(ui, |ui| {
                        if let Some(all) = library(ui, content::preset_names()) {
                            for name in all {
                                ui.selectable_value(preset, name.to_string(), readable(name));
                            }
                        }
                    });
                    ui.end_row();
                }
                EffectKind::Emitter { recipe, scale, strength } => {
                    ui.label("Recipe");
                    ui.label(readable(recipe));
                    ui.end_row();
                    slider(ui, "Size", scale, 0.1..=5.0);
                    slider(ui, "Strength", strength, 0.0..=1.0);
                }
                EffectKind::Debris { count: n, power, gravity, color: c } => {
                    count(ui, "Pieces", n, 1..=400);
                    slider(ui, "Power", power, 0.0..=20.0);
                    slider(ui, "Gravity", gravity, -10.0..=30.0);
                    color(ui, "Colour", c);
                }
                EffectKind::Cape { size, grid, color: c, .. } => {
                    slider(ui, "Width", &mut size[0], 0.1..=10.0);
                    slider(ui, "Height", &mut size[1], 0.1..=10.0);
                    count(ui, "Columns", &mut grid[0], 2..=64);
                    count(ui, "Rows", &mut grid[1], 2..=64);
                    color(ui, "Colour", c);
                }
            }
            ui.label("Variation");
            ui.add(DragValue::new(&mut fx.seed).range(0..=1_000_000u64))
                .on_hover_text("Another number, another course");
            ui.end_row();
            ui.label("Moves with");
            node_choice(ui, "follow", "nothing", &mut fx.follow);
            if let EffectKind::Cape { hides, .. } = &mut fx.kind {
                ui.label("Replaces");
                node_choice(ui, "hides", "nothing", hides);
            }
        });
        egui::Grid::new("effect place").num_columns(4).spacing([4.0, 4.0]).show(ui, |ui| {
            let mut at = Vec3::from_array(fx.at);
            if vector(ui, "Place", &mut at, 0.02, "") {
                fx.at = at.to_array();
            }
            if let EffectKind::Cape { wind, .. } = &mut fx.kind {
                let mut w = Vec3::from_array(*wind);
                if vector(ui, "Wind", &mut w, 0.05, "") {
                    *wind = w.to_array();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Belongs to");
            let film = matches!(item, Item::FilmEffect(_));
            owner |= ui.selectable_label(!film, "this shot").on_hover_text("Moves with the shot").clicked() && film;
            owner |= ui.selectable_label(film, "the film").on_hover_text("Stays at its time").clicked() && !film;
        });
    });
    if fx != before {
        let id = if let Item::Effect(i) | Item::FilmEffect(i) = item { i as u64 } else { 0 };
        e.put_effect(item, fx, key("effect", id));
    }
    if owner {
        e.change_effect_owner(item);
    }
}

// ------------------------------------------------------------ captions

fn captions(ui: &mut egui::Ui, e: &mut Editor, shot: &Shot) {
    for (i, c) in shot.captions.iter().enumerate().rev() {
        let name = if c.text.is_empty() { "(empty)" } else { &c.text };
        if entry(ui, e, Item::Caption(i), name, false) {
            caption_fields(ui, e, shot, i);
        }
    }
    ui.menu_button("Add caption", |ui| {
        let Some(all) = library(ui, content::caption_styles()) else { return };
        for s in all {
            if ui.button(readable(&s.text)).clicked() {
                e.add_caption("New text", &s.text);
                e.through_camera = e.posed().render_camera().is_some();
                ui.close();
            }
        }
    });
}

fn caption_fields(ui: &mut egui::Ui, e: &mut Editor, shot: &Shot, i: usize) {
    let Some(before) = shot.captions.get(i) else { return };
    let mut c: Caption = before.clone();
    ui.indent("caption", |ui| {
        ui.add(egui::TextEdit::multiline(&mut c.text).desired_rows(2).desired_width(f32::INFINITY));
        fields(ui, "caption", |ui| {
            ui.label("Style");
            ui.menu_button("Take over...", |ui| {
                if let Some(all) = library(ui, content::caption_styles()) {
                    for s in all {
                        if ui.button(readable(&s.text)).clicked() {
                            c = c.styled(s);
                            ui.close();
                        }
                    }
                }
            });
            ui.end_row();
            seconds(ui, "Start", &mut c.at, 0.0);
            open_end(ui, &mut c.seconds, before.length(shot.seconds));
            ui.label("Font");
            egui::ComboBox::from_id_salt("font").selected_text(c.font.as_str()).show_ui(ui, |ui| {
                for name in studio_render::font_names() {
                    ui.selectable_value(&mut c.font, name.to_string(), name);
                }
            });
            ui.end_row();
            slider(ui, "Size", &mut c.size, 0.01..=0.5);
            slider(ui, "Weight", &mut c.weight, 0.0..=1.0);
            color(ui, "Colour", &mut c.color);
            slider(ui, "Across", &mut c.position[0], 0.0..=1.0);
            slider(ui, "Down", &mut c.position[1], 0.0..=1.0);
            slider(ui, "Line length", &mut c.width, 0.05..=1.0);
            ui.label("Align");
            ui.horizontal(|ui| {
                for (name, align) in ALIGNS {
                    ui.selectable_value(&mut c.align, align, readable(name));
                }
            });
            ui.end_row();
            slider(ui, "Outline", &mut c.outline, 0.0..=0.3);
            color(ui, "Outline colour", &mut c.outline_color);
            slider(ui, "Box", &mut c.plate, 0.0..=1.0);
            motion(ui, "Comes", &mut c.enter);
            motion(ui, "Goes", &mut c.leave);
        });
    });
    if c != *before {
        e.change_shot("Edit caption", Some(key("caption", i as u64)), |s| s.captions[i] = c);
    }
}

fn motion(ui: &mut egui::Ui, label: &str, v: &mut Entrance) {
    ui.label(label);
    ui.horizontal(|ui| {
        let name = MOTIONS.iter().find(|(_, m)| *m == v.motion).map_or("cut", |(n, _)| n);
        let before = v.motion;
        egui::ComboBox::from_id_salt(label).selected_text(readable(name)).width(70.0).show_ui(ui, |ui| {
            for (name, m) in MOTIONS {
                ui.selectable_value(&mut v.motion, m, readable(name));
            }
        });
        if v.motion == Motion::Cut {
            v.seconds = 0.0;
        } else if before == Motion::Cut {
            v.seconds = 0.3;
        }
        let field = DragValue::new(&mut v.seconds).range(0.0..=60.0).speed(0.01).max_decimals(3).suffix(" s");
        ui.add_enabled(v.motion != Motion::Cut, field);
    });
    ui.end_row();
}

// ------------------------------------------------------------ backdrop

fn backdrop(ui: &mut egui::Ui, e: &mut Editor, shot: &Shot) {
    let film = e.backdrop_here();
    let (mut b, mut light, mut empty) = (shot.backdrop, shot.world_light, shot.empty);
    let kind = |b: &Option<Backdrop>| match b {
        None => "Film",
        Some(b) if b.radial => "Round",
        Some(b) if b.from == b.to => "Colour",
        Some(_) => "Gradient",
    };
    let now = kind(&b);
    ui.horizontal(|ui| {
        for (name, hint) in [
            ("Film", "The backdrop of the whole film"),
            ("Colour", "One colour"),
            ("Gradient", "From top to bottom"),
            ("Round", "From the middle to the edge"),
        ] {
            if ui.selectable_label(now == name, name).on_hover_text(hint).clicked() && now != name {
                b = match name {
                    "Film" => None,
                    "Colour" => Some(Backdrop { radial: false, from: film.from, to: film.from }),
                    "Round" => Some(Backdrop { radial: true, ..film }),
                    // One colour becomes a gradient by getting darker below.
                    _ if film.from == film.to => {
                        Some(Backdrop { radial: false, from: film.from, to: film.from.map(|v| v * 0.5) })
                    }
                    _ => Some(Backdrop { radial: false, ..film }),
                };
            }
        }
    });
    ui.horizontal(|ui| {
        ui.menu_button("Sky", |ui| {
            if let Some(all) = library(ui, content::skies()) {
                for name in all.keys() {
                    if ui.button(name).clicked() {
                        e.set_sky(name);
                        ui.close();
                    }
                }
            }
        });
        ui.menu_button("Environment", |ui| {
            for name in content::set_names() {
                if ui.button(readable(&name)).clicked() {
                    e.set_environment(&name);
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Backdrop and light of a set, without its objects");
    });
    fields(ui, "backdrop", |ui| {
        if let Some(b) = &mut b {
            if now == "Colour" && b.from == b.to {
                color(ui, "Colour", &mut b.from);
                b.to = b.from;
            } else {
                let names = if b.radial { ("Middle", "Edge") } else { ("Top", "Bottom") };
                color(ui, names.0, &mut b.from);
                color(ui, names.1, &mut b.to);
            }
        }
    });
    let mut own = light.is_some();
    if ui.checkbox(&mut own, "Own light from the sky").changed() {
        let s = e.project().settings();
        light = own.then_some(WorldLight {
            ambient: s.ambient,
            top: s.env_top,
            horizon: s.env_horizon,
            bottom: s.env_bottom,
            intensity: s.env_intensity,
        });
    }
    if let Some(w) = &mut light {
        fields(ui, "sky light", |ui| {
            slider(ui, "Ambient", &mut w.ambient, 0.0..=2.0);
            slider(ui, "Reflections", &mut w.intensity, 0.0..=2.0);
            color(ui, "Sky light", &mut w.top);
            color(ui, "Horizon light", &mut w.horizon);
            color(ui, "Ground light", &mut w.bottom);
        });
    }
    ui.checkbox(&mut empty, "Hide the scene").on_hover_text("Only backdrop, effects and captions, as on a title card");
    if (b, light, empty) != (shot.backdrop, shot.world_light, shot.empty) {
        e.change_shot("Edit backdrop", Some(key("backdrop", 0)), |s| {
            (s.backdrop, s.world_light, s.empty) = (b, light, empty);
        });
    }
}

// -------------------------------------------------------------- poster

const SIZES: [(&str, u32, u32); 6] = [
    ("Poster 4:5", 1080, 1350),
    ("Poster 2:3", 2000, 3000),
    ("Square", 1080, 1080),
    ("Phone", 1080, 1920),
    ("Screen", 1920, 1080),
    ("Big screen", 3840, 2160),
];

fn poster(ui: &mut egui::Ui, e: &mut Editor, shot: &Shot, now: f32) {
    if ui.button("Make a poster of this moment").on_hover_text("A copy beside the film, on the Shots tab").clicked() {
        e.make_poster();
        return;
    }
    let mut on = shot.picture.is_some();
    let mut p = shot.picture.unwrap_or(Still { width: 1080, height: 1350, at: now });
    ui.checkbox(&mut on, "This shot is a poster");
    if on {
        fields(ui, "poster", |ui| {
            ui.label("Size");
            ui.horizontal(|ui| {
                let (lo, hi) = Still::SIDES;
                ui.add(DragValue::new(&mut p.width).range(lo..=hi));
                ui.label("x");
                ui.add(DragValue::new(&mut p.height).range(lo..=hi));
                ui.menu_button("Sizes", |ui| {
                    for (name, w, h) in SIZES {
                        if ui.button(format!("{name}  {w} x {h}")).clicked() {
                            (p.width, p.height) = (w, h);
                            ui.close();
                        }
                    }
                });
            });
            ui.end_row();
            seconds(ui, "Moment", &mut p.at, 0.0);
        });
        if ui.button("Moment at the playhead").clicked() {
            p.at = now;
        }
    }
    let new = on.then_some(p);
    if new != shot.picture {
        e.change_shot("Poster", Some(key("poster", 0)), |s| s.picture = new);
    }
}

/// Heading of the right panel: what is edited there.
pub fn side_tabs(ui: &mut egui::Ui, shot: &mut bool) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        for (value, text) in [(false, "Object"), (true, "Shot")] {
            let color = if *shot == value { ACCENT } else { Color32::from_gray(190) };
            ui.selectable_value(shot, value, RichText::new(text).color(color));
        }
    });
}
