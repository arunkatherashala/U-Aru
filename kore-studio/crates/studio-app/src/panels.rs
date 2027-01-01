//! Outliner, inspector and the bottom panel.

use crate::editor::Editor;
use crate::light_panel;
use crate::theme::{ACCENT, AXES, ERROR, MUTED};
use eframe::egui::{self, Align2, Color32, DragValue, FontId, RichText, Sense, Slider, Stroke};
use std::sync::Arc;
use studio_core::animation::{self, on_material, on_node};
use studio_core::glam::Vec3;
use studio_core::timeline::{number, Property};
use studio_core::{
    AssetId, Background, CameraData, Command, Material, MeshAsset, MeshSource, NodeId, NodeKind, Primitive,
    RenderSettings,
};

// ------------------------------------------------------------ outliner

struct Row {
    id: NodeId,
    depth: usize,
    has_children: bool,
}

pub fn outliner(ui: &mut egui::Ui, e: &mut Editor, filter: &mut String) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.strong("Scene");
        let nodes = e.project().scene().len();
        ui.label(RichText::new(format!("{nodes} nodes")).color(MUTED).small());
    });
    ui.add(egui::TextEdit::singleline(filter).hint_text("Find by name").desired_width(f32::INFINITY));
    let rows = rows(e, filter);
    let height = 20.0;
    let mut dropped: Option<(NodeId, Option<NodeId>)> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, height, rows.len() + 1, |ui, range| {
        for i in range {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::click_and_drag());
            // The row after the last one is empty: dropping there moves to the top level.
            let Some(row) = rows.get(i) else {
                if let Some(node) = response.dnd_release_payload::<NodeId>() {
                    dropped = Some((*node, None));
                }
                if response.clicked() {
                    e.select(None, false);
                }
                continue;
            };
            draw_row(ui, e, row, rect, &response);
            if let Some(node) = response.dnd_release_payload::<NodeId>() {
                dropped = Some((*node, Some(row.id)));
            }
        }
    });
    if let Some((node, parent)) = dropped {
        e.reparent(node, parent);
    }
}

fn rows(e: &Editor, filter: &str) -> Vec<Row> {
    let scene = e.project().scene();
    let filter = filter.trim().to_lowercase();
    let mut hidden_below: Option<usize> = None;
    let mut out = Vec::new();
    for v in scene.walk() {
        let Some(n) = scene.get(v.id) else { continue };
        let has_children = !n.children.is_empty();
        if !filter.is_empty() {
            if n.name.to_lowercase().contains(&filter) {
                out.push(Row { id: v.id, depth: 0, has_children: false });
            }
            continue;
        }
        if hidden_below.is_some_and(|d| v.depth > d) {
            continue;
        }
        hidden_below = e.closed.contains(&v.id).then_some(v.depth);
        out.push(Row { id: v.id, depth: v.depth, has_children });
    }
    out
}

fn draw_row(ui: &mut egui::Ui, e: &mut Editor, row: &Row, rect: egui::Rect, r: &egui::Response) {
    let Some(n) = e.project().scene().get(row.id) else { return };
    let (name, visible, kind) = (n.name.clone(), n.visible, n.kind);
    let selected = e.selection.contains(&row.id);
    let painter = ui.painter_at(rect);
    if selected {
        painter.rect_filled(rect, 3.0, ui.visuals().selection.bg_fill);
    } else if r.dnd_hover_payload::<NodeId>().is_some() {
        painter.rect_stroke(rect, 3.0, Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
    } else if r.hovered() {
        painter.rect_filled(rect, 3.0, Color32::from_gray(46));
    }
    let mid = rect.center().y;
    let left = rect.left() + 4.0 + row.depth.min(16) as f32 * 13.0;

    let arrow = egui::Rect::from_center_size(egui::pos2(left + 5.0, mid), egui::vec2(14.0, 18.0));
    if row.has_children {
        let closed = e.closed.contains(&row.id);
        let c = arrow.center();
        let points = if closed {
            vec![c + egui::vec2(-2.0, -4.0), c + egui::vec2(3.0, 0.0), c + egui::vec2(-2.0, 4.0)]
        } else {
            vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(4.0, -2.0), c + egui::vec2(0.0, 3.0)]
        };
        painter.add(egui::Shape::convex_polygon(points, MUTED, Stroke::NONE));
        if ui.interact(arrow, r.id.with("arrow"), Sense::click()).clicked() && !e.closed.remove(&row.id) {
            e.closed.insert(row.id);
        }
    }
    let dot = match kind {
        NodeKind::Group => Color32::from_gray(150),
        NodeKind::Mesh { .. } => Color32::from_rgb(110, 170, 235),
        NodeKind::Light(_) => Color32::from_rgb(250, 210, 90),
        NodeKind::Camera(_) => Color32::from_rgb(150, 215, 140),
    };
    painter.circle_filled(egui::pos2(left + 18.0, mid), 3.5, dot);
    let color = match (visible, selected) {
        (false, _) => Color32::from_gray(105),
        (true, true) => Color32::WHITE,
        (true, false) => Color32::from_gray(210),
    };
    let label = if name.is_empty() { kind.label().to_string() } else { name.replace('\n', " ") };
    let clip = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - 26.0, rect.bottom()));
    painter.with_clip_rect(clip).text(
        egui::pos2(left + 27.0, mid),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        color,
    );
    let eye = egui::Rect::from_center_size(egui::pos2(rect.right() - 13.0, mid), egui::vec2(20.0, 18.0));
    let eye_response = ui.interact(eye, r.id.with("eye"), Sense::click()).on_hover_text("Show or hide");
    let c = eye.center();
    if visible {
        painter.circle_stroke(c, 4.5, Stroke::new(1.2, MUTED));
        painter.circle_filled(c, 1.8, MUTED);
    } else {
        painter.line_segment([c - egui::vec2(5.0, 0.0), c + egui::vec2(5.0, 0.0)], Stroke::new(1.2, MUTED));
    }
    if eye_response.clicked() {
        e.run(if visible { "Hide" } else { "Show" }, Command::SetVisible { node: row.id, to: !visible });
    } else if r.clicked() {
        let add = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
        e.select(Some(row.id), add);
    }
    if r.double_clicked() {
        e.select(Some(row.id), false);
        e.frame(true);
    }
    r.dnd_set_drag_payload(row.id);
}

// ------------------------------------------------------------ inspector

/// Undo key of an inspector field.
pub(crate) fn key(name: &str, id: u64) -> u64 {
    egui::Id::unique(("inspector", name, id)).value()
}

pub fn inspector(ui: &mut egui::Ui, e: &mut Editor) {
    ui.add_space(4.0);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        match e.selection.last().copied() {
            Some(id) => node_section(ui, e, id),
            None => {
                ui.strong("Project");
                ui.label(RichText::new("Select something to edit it.").color(MUTED));
            }
        }
        ui.add_space(6.0);
        egui::CollapsingHeader::new("Film and world").default_open(e.selection.is_empty()).show(ui, |ui| {
            settings_section(ui, e);
        });
        egui::CollapsingHeader::new("Particles").show(ui, |ui| light_panel::emitters(ui, e));
    });
}

fn node_section(ui: &mut egui::Ui, e: &mut Editor, id: NodeId) {
    let Some(n) = e.posed().scene().get(id).cloned() else { return };
    ui.horizontal(|ui| {
        ui.strong(n.kind.label());
        if e.selection.len() > 1 {
            let text = format!("last of {} selected", e.selection.len());
            ui.label(RichText::new(text).color(MUTED).small());
        }
    });
    let mut name = n.name.clone();
    if ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY)).changed() {
        e.run_merged("Rename", Command::SetName { node: id, to: name }, key("name", id.0));
    }
    ui.add_space(4.0);

    let mut t = n.transform;
    let mut degrees = e.euler(id, &t);
    egui::Grid::new("transform").num_columns(4).spacing([4.0, 4.0]).show(ui, |ui| {
        if vector(ui, "Position", &mut t.translation, 0.02, "") {
            e.edit_transforms("Move", &[(id, t)], &[Property::Position], key("position", id.0));
        }
        if vector(ui, "Rotation", &mut degrees, 0.5, "°") {
            e.set_euler(id, degrees, key("rotation", id.0));
        }
        if vector(ui, "Scale", &mut t.scale, 0.01, "") {
            e.edit_transforms("Scale", &[(id, t)], &[Property::Scale], key("scale", id.0));
        }
    });
    ui.separator();
    match n.kind {
        NodeKind::Group => {
            ui.label(RichText::new(format!("{} children", n.children.len())).color(MUTED));
        }
        NodeKind::Mesh { mesh, material } => {
            mesh_section(ui, e, mesh);
            ui.separator();
            material_section(ui, e, material);
        }
        NodeKind::Light(l) => light_panel::light(ui, e, id, l),
        NodeKind::Camera(mut c) => {
            let before = c;
            fields(ui, "camera", |ui| {
                slider(ui, "View angle", &mut c.fov_y_degrees, 5.0..=120.0);
                slider(ui, "Near limit", &mut c.near, 0.01..=5.0);
            });
            let lens = animation::focal(&c);
            ui.label(RichText::new(format!("{lens:.0} mm lens")).color(MUTED));
            if c.fov_y_degrees != before.fov_y_degrees {
                let lens = on_node(id, Property::Lens);
                let value = if e.is_animated(lens) {
                    (lens, number(animation::focal(&c)))
                } else {
                    (on_node(id, Property::Fov), number(c.fov_y_degrees))
                };
                e.edit_values("Edit camera", &[value], key("camera", id.0));
            }
            if c.near != before.near {
                let Some(NodeKind::Camera(own)) = e.project().scene().get(id).map(|n| n.kind) else { return };
                let to = NodeKind::Camera(CameraData { near: c.near, ..own });
                e.run_merged("Edit camera", Command::SetKind { node: id, to }, key("camera near", id.0));
            }
            light_panel::lens(ui, e, id, &before);
            let active = e.posed().render_camera().is_some_and(|(a, _)| a == id);
            if ui.add_enabled(!active, egui::Button::new("Use for the film")).clicked() {
                let s = RenderSettings { active_camera: Some(id), ..*e.project().settings() };
                e.run("Set film camera", Command::SetSettings(s));
            }
        }
    }
}

fn mesh_section(ui: &mut egui::Ui, e: &mut Editor, id: AssetId) {
    let Some(asset) = e.project().meshes().get(&id).cloned() else { return };
    let used = e.project().scene().iter().filter(|(_, n)| matches!(n.kind, NodeKind::Mesh { mesh, .. } if mesh == id));
    let mut info = format!("{} triangles", asset.data.triangle_count());
    let users = used.count();
    if users > 1 {
        info += &format!(", shared by {users} nodes");
    }
    ui.strong("Shape");
    ui.label(RichText::new(info).color(MUTED));
    let MeshSource::Primitive(before) = asset.source else {
        ui.label(RichText::new(format!("Imported: {}", asset.name)).color(MUTED));
        return;
    };
    let mut p = before;
    fields(ui, "shape", |ui| match &mut p {
        Primitive::Cube { size } => slider(ui, "Size", size, 0.01..=50.0),
        Primitive::Sphere { radius, segments, rings } => {
            slider(ui, "Radius", radius, 0.01..=50.0);
            count(ui, "Segments", segments, 3..=256);
            count(ui, "Rings", rings, 2..=128);
        }
        Primitive::Plane { size, subdivisions } => {
            slider(ui, "Size", size, 0.01..=500.0);
            count(ui, "Divisions", subdivisions, 1..=256);
        }
        Primitive::Piece { size, .. } => {
            size.iter_mut().zip(["Width", "Height", "Depth"]).for_each(|(v, l)| slider(ui, l, v, 0.05..=20.0));
        }
    });
    if p != before && p.validate().is_ok() {
        let to = MeshAsset { name: asset.name.clone(), ..MeshAsset::primitive(p) };
        e.run_merged("Edit shape", Command::PutMesh { id, to: Some(Arc::new(to)) }, key("shape", id.0));
    }
}

fn material_section(ui: &mut egui::Ui, e: &mut Editor, id: AssetId) {
    let Some(before) = e.posed().materials().get(&id).cloned() else { return };
    let mut m = before.clone();
    ui.horizontal(|ui| {
        ui.strong("Material");
        ui.menu_button("Surface", |ui| match killer_vm::content::surface_names() {
            Ok(all) => {
                for name in all {
                    if ui.button(name.replace('_', " ")).clicked() {
                        e.set_surface(id, name);
                        ui.close();
                    }
                }
            }
            Err(error) => drop(ui.colored_label(ERROR, error.0)),
        })
        .response
        .on_hover_text("From killer/libs/materials.killer; the colour stays");
    });
    ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(f32::INFINITY));
    fields(ui, "material", |ui| {
        color(ui, "Colour", &mut m.color);
        color(ui, "Glow", &mut m.emissive);
        slider(ui, "Roughness", &mut m.roughness, 0.0..=1.0);
        slider(ui, "Metal", &mut m.metallic, 0.0..=1.0);
        slider(ui, "Specular", &mut m.specular, 0.0..=1.0);
        slider(ui, "Clear coat", &mut m.clearcoat, 0.0..=1.0);
        slider(ui, "Subsurface", &mut m.subsurface, 0.0..=1.0);
        slider(ui, "Occlusion", &mut m.ao, 0.0..=1.0);
        slider(ui, "Bumps", &mut m.normal_strength, 0.0..=2.0);
        slider(ui, "Variation", &mut m.variation, 0.0..=1.0);
        slider(ui, "Grain size", &mut m.noise_scale, 0.5..=40.0);
        slider(ui, "Opacity", &mut m.opacity, 0.0..=1.0);
        ui.label("Pattern");
        let names = studio_core::asset::PATTERN_NAMES;
        let shown = |i: usize| names.get(i).map_or("?".into(), |n| n.replace('_', " "));
        egui::ComboBox::from_id_salt("pattern").selected_text(shown(m.pattern.into())).show_ui(ui, |ui| {
            for i in 0..names.len() {
                ui.selectable_value(&mut m.pattern, i as u8, shown(i));
            }
        });
        ui.end_row();
        slider(ui, "Pattern detail", &mut m.detail, 0.0..=1.0);
        slider(ui, "Pattern depth", &mut m.pore, 0.0..=1.0);
        slider(ui, "Wear", &mut m.wear, 0.0..=1.0);
        slider(ui, "Sheen", &mut m.sheen, 0.0..=1.0);
        slider(ui, "Fold shade", &mut m.fold_shade, 0.0..=1.0);
        slider(ui, "Folds", &mut m.fold_freq, 1.0..=40.0);
        slider(ui, "Curl shade", &mut m.curl_shade, 0.0..=1.0);
    });
    if m.name != before.name {
        let Some(own) = e.project().materials().get(&id).cloned() else { return };
        let to = Some(Material { name: m.name.clone(), ..own });
        e.run_merged("Rename material", Command::PutMaterial { id, to }, key("material name", id.0));
    }
    if m.pattern != before.pattern {
        e.end_drag();
        e.set_pattern(id, m.pattern);
        e.end_drag();
    }
    let values: Vec<_> =
        animation::material_changes(&before, &m).into_iter().map(|(p, v)| (on_material(id, p), v)).collect();
    e.edit_values("Edit material", &values, key("material", id.0));
}

fn settings_section(ui: &mut egui::Ui, e: &mut Editor) {
    let before = *e.project().settings();
    let mut s = before;
    let mut name = e.project().name().to_string();
    if ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY)).changed() {
        e.run_merged("Rename project", Command::SetProjectName(name), key("project", 0));
    }
    fields(ui, "settings", |ui| {
        count(ui, "Width", &mut s.width, 16..=7680);
        count(ui, "Height", &mut s.height, 16..=4320);
        count(ui, "Frames/s", &mut s.fps, 1..=120);
        count(ui, "Frames", &mut s.frames, 1..=1_000_000);
        slider(ui, "Ambient", &mut s.ambient, 0.0..=2.0);
        slider(ui, "Reflections", &mut s.env_intensity, 0.0..=2.0);
        light_panel::look(ui, &mut s);
        color(ui, "Sky light", &mut s.env_top);
        color(ui, "Horizon light", &mut s.env_horizon);
        color(ui, "Ground light", &mut s.env_bottom);
        match &mut s.background {
            Background::Vertical { top, bottom } => {
                color(ui, "Backdrop top", top);
                color(ui, "Backdrop bottom", bottom);
            }
            Background::Radial { center, edge } => {
                color(ui, "Backdrop centre", center);
                color(ui, "Backdrop edge", edge);
            }
        }
    });
    if s != before {
        e.run_merged("Edit film settings", Command::SetSettings(s), key("settings", 0));
    }
}

pub(crate) fn fields(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([8.0, 4.0]).show(ui, add);
}

pub(crate) fn slider(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.label(label);
    // Values outside the slider stay as they are until they are moved.
    ui.add(Slider::new(v, range).clamping(egui::SliderClamping::Edits));
    ui.end_row();
}

pub(crate) fn count(ui: &mut egui::Ui, label: &str, v: &mut u32, range: std::ops::RangeInclusive<u32>) {
    ui.label(label);
    ui.add(DragValue::new(v).range(range).clamp_existing_to_range(false));
    ui.end_row();
}

pub(crate) fn color(ui: &mut egui::Ui, label: &str, v: &mut [f32; 3]) {
    ui.label(label);
    let before = v.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    let mut bytes = before;
    ui.color_edit_button_srgb(&mut bytes);
    if bytes != before {
        *v = bytes.map(|c| c as f32 / 255.0);
    }
    ui.end_row();
}

pub(crate) fn vector(ui: &mut egui::Ui, label: &str, v: &mut Vec3, speed: f64, suffix: &str) -> bool {
    ui.label(label);
    let mut changed = false;
    for (i, axis) in AXES.iter().enumerate() {
        ui.scope(|ui| {
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, axis.gamma_multiply(0.55));
            let field = DragValue::new(&mut v[i]).speed(speed).max_decimals(3).suffix(suffix);
            changed |= ui.add_sized([58.0, 20.0], field).changed();
        });
    }
    ui.end_row();
    changed && v.is_finite()
}

// ------------------------------------------------------------ bottom panel

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Timeline,
    Shots,
    Script,
    World,
}

/// The project as Killer text, editable.
#[derive(Default)]
pub struct ScriptPanel {
    text: String,
    /// Content the text was made from.
    source: Option<(u64, u64)>,
    edited: bool,
    error: Option<String>,
}

impl ScriptPanel {
    pub fn show(&mut self, ui: &mut egui::Ui, e: &mut Editor, generation: u64) {
        let now = (generation, e.history().state_id());
        // Never throw typed text away.
        if self.source != Some(now) && !self.edited {
            self.text = e.script();
            self.source = Some(now);
            self.error = None;
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(self.edited, egui::Button::new("Apply")).clicked() {
                match e.apply_script(&self.text) {
                    Ok(()) => {
                        self.edited = false;
                        self.source = None;
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            if ui.add_enabled(self.edited, egui::Button::new("Discard edits")).clicked() {
                self.edited = false;
                self.source = None;
            }
            ui.separator();
            if ui.button("Bake physics").clicked() {
                match e.bake_simulations() {
                    Ok(report) => {
                        self.error = Some(format!("✓ Physics baked:\n{}", report));
                        self.edited = false;
                    }
                    Err(error) => self.error = Some(format!("✗ Bake failed: {}", error)),
                }
            }
            match &self.error {
                Some(error) => ui.colored_label(ERROR, error),
                None if self.edited && self.source != Some(now) => {
                    ui.colored_label(ACCENT, "The scene has changed since; Apply replaces it with this text.")
                }
                None => ui.label(RichText::new("The scene as a Killer script. Edit it, then Apply.").color(MUTED)),
            };
        });
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let edit = egui::TextEdit::multiline(&mut self.text).code_editor().desired_width(f32::INFINITY);
            if ui.add(edit).changed() {
                self.edited = true;
                self.error = None;
            }
        });
    }
}
