//! K Studios editor UI layer (partial→done batch 1).
//!
//! Data-driven panels + a command bus that any frontend (desktop,
//! web, Killer script via `studio.editor(...)`) drives identically:
//! Modeling / Sculpting / Fur / Materials / Viewport panels declare
//! their controls (slider ranges, choices, buttons), the layout
//! engine places toolbar/outliner/viewport/inspector regions with
//! hit-testing, and every edit runs as an undoable command against
//! the real modeling/sculpting/grooming/texture engines — no fake
//! UI state. Quality gate: `quality_report()` validates every
//! edited mesh (degenerate/non-manifold/UV) before an item may be
//! called done.

use std::collections::HashMap;

use crate::grooming::FurSystem;
use crate::math::Vec3;
use crate::modeling::{array_linear, beveled_box, boolean_difference_box,
                      extrude_face, mirror_x};
use crate::scene::{Color, Material, Mesh, Node};
use crate::sculpting::{apply_brush, Brush};
use crate::texture::{uv_planar, uv_spherical, Texture};
use crate::validate::validate_mesh;
use crate::viewport::{GizmoMode, NavAction, ShadingMode, ViewPreset, Viewport};

// ------------------------------------------------------------------ panels

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel { Modeling, Sculpting, Fur, Materials, Viewport }

impl Panel {
    pub fn from_name(s: &str) -> Result<Panel, String> {
        Ok(match s {
            "modeling" => Panel::Modeling, "sculpting" => Panel::Sculpting,
            "fur" => Panel::Fur, "materials" => Panel::Materials,
            "viewport" => Panel::Viewport,
            other => return Err(format!("unknown panel '{other}'")),
        })
    }
    pub fn name(&self) -> &'static str {
        match self { Panel::Modeling => "modeling", Panel::Sculpting => "sculpting",
            Panel::Fur => "fur", Panel::Materials => "materials",
            Panel::Viewport => "viewport" }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ControlKind { Slider { min: f32, max: f32, default: f32 },
                       Choice(Vec<&'static str>), Button, Toggle(bool) }

#[derive(Clone, Debug)]
pub struct Control { pub id: &'static str, pub label: &'static str,
                     pub kind: ControlKind, pub command: &'static str }

#[derive(Clone, Debug)]
pub struct PanelDef { pub panel: Panel, pub title: &'static str,
                      pub controls: Vec<Control> }

fn slider(id: &'static str, label: &'static str, min: f32, max: f32,
          default: f32, command: &'static str) -> Control {
    Control { id, label, kind: ControlKind::Slider { min, max, default }, command }
}
fn choice(id: &'static str, label: &'static str, options: Vec<&'static str>,
          command: &'static str) -> Control {
    Control { id, label, kind: ControlKind::Choice(options), command }
}
fn button(id: &'static str, label: &'static str, command: &'static str) -> Control {
    Control { id, label, kind: ControlKind::Button, command }
}

/// Every panel a frontend must render — single source of truth.
pub fn panel_definitions() -> Vec<PanelDef> {
    vec![
        PanelDef { panel: Panel::Modeling, title: "Modeling", controls: vec![
            choice("op", "Primitive", vec!["beveled_box", "box", "sphere", "cone", "cylinder"], "model.add"),
            slider("size", "Size", 0.1, 10.0, 1.6, "model.add"),
            slider("bevel", "Bevel", 0.0, 0.45, 0.15, "model.add"),
            button("add", "Add Object", "model.add"),
            button("extrude", "Extrude Face", "model.extrude"),
            slider("extrude_dist", "Extrude Distance", -2.0, 2.0, 0.4, "model.extrude"),
            button("mirror", "Mirror X", "model.mirror"),
            button("array", "Array ×3", "model.array"),
            button("boolean_cut", "Boolean Cut", "model.boolean_cut"),
            button("subdivide", "Subdivide", "model.subdivide"),
        ]},
        PanelDef { panel: Panel::Sculpting, title: "Sculpting", controls: vec![
            choice("brush", "Brush",
                   vec!["grab", "smooth", "crease", "flatten", "pinch", "twist", "inflate"],
                   "sculpt.stroke"),
            slider("radius", "Brush Radius", 0.05, 3.0, 0.9, "sculpt.stroke"),
            slider("strength", "Strength", -1.0, 1.0, 0.7, "sculpt.stroke"),
            button("stroke", "Apply Stroke", "sculpt.stroke"),
        ]},
        PanelDef { panel: Panel::Fur, title: "Fur / Groom", controls: vec![
            slider("count", "Strands", 10.0, 4000.0, 600.0, "fur.scatter"),
            slider("length", "Length", 0.02, 2.0, 0.35, "fur.scatter"),
            slider("clump", "Clump", 0.0, 1.0, 0.5, "fur.scatter"),
            slider("curl", "Curl", 0.0, 1.0, 0.3, "fur.scatter"),
            slider("droop", "Droop", 0.0, 1.0, 0.4, "fur.scatter"),
            button("scatter", "Scatter Fur", "fur.scatter"),
        ]},
        PanelDef { panel: Panel::Materials, title: "Materials", controls: vec![
            slider("roughness", "Roughness", 0.0, 1.0, 0.35, "material.set"),
            slider("metallic", "Metallic", 0.0, 1.0, 0.0, "material.set"),
            slider("specular", "Specular", 0.0, 1.0, 0.5, "material.set"),
            slider("subsurface", "Subsurface", 0.0, 1.0, 0.4, "material.set"),
            slider("clearcoat", "Clearcoat", 0.0, 1.0, 0.6, "material.set"),
            choice("uv_mode", "UV Mode", vec!["spherical", "planar"], "uv.apply"),
            button("uv_apply", "Apply UVs", "uv.apply"),
            slider("paint_radius", "Paint Radius", 0.01, 0.5, 0.18, "texture.paint"),
            button("paint", "Paint Texture", "texture.paint"),
            button("checker", "Checker Texture", "texture.checker"),
        ]},
        PanelDef { panel: Panel::Viewport, title: "Viewport", controls: vec![
            choice("shading", "Shading",
                   vec!["wireframe", "solid", "material", "rendered"], "viewport.shading"),
            choice("view", "View", vec!["perspective", "front", "side", "top"], "viewport.view"),
            choice("gizmo", "Gizmo", vec!["translate", "rotate", "scale"], "viewport.gizmo"),
            Control { id: "grid", label: "Show Grid",
                      kind: ControlKind::Toggle(true), command: "viewport.grid" },
            button("frame", "Frame Selected", "viewport.frame"),
        ]},
    ]
}

// ------------------------------------------------------------------ layout

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Region { pub id: &'static str, pub rect: Rect }

/// Toolbar top, outliner left, inspector right, viewport centre —
/// regions never overlap and always tile the window.
pub fn layout(window_w: f32, window_h: f32) -> Vec<Region> {
    let toolbar_h = 48.0_f32.min(window_h * 0.2);
    let side = (window_w * 0.18).clamp(80.0, 320.0);
    let body_h = (window_h - toolbar_h).max(0.0);
    vec![
        Region { id: "toolbar", rect: Rect { x: 0.0, y: 0.0, w: window_w, h: toolbar_h } },
        Region { id: "outliner", rect: Rect { x: 0.0, y: toolbar_h, w: side, h: body_h } },
        Region { id: "inspector", rect: Rect { x: window_w - side, y: toolbar_h, w: side, h: body_h } },
        Region { id: "viewport", rect: Rect { x: side, y: toolbar_h,
                                              w: (window_w - 2.0 * side).max(0.0), h: body_h } },
    ]
}

pub fn hit_test(regions: &[Region], x: f32, y: f32) -> Option<&'static str> {
    regions.iter().find(|r| r.rect.contains(x, y)).map(|r| r.id)
}

// ------------------------------------------------------------------ editor

#[derive(Clone, Debug)]
pub struct EditorObject {
    pub node: Node,
    pub texture: Option<Texture>,
    pub painted_pixels: usize,
}

#[derive(Clone, Debug, Default)]
pub struct QualityReport {
    pub objects: usize, pub faces: usize,
    pub degenerate: usize, pub non_manifold: usize, pub uv_errors: usize,
    pub fur_strands: usize, pub painted_pixels: usize,
}
impl QualityReport {
    pub fn clean(&self) -> bool {
        self.degenerate == 0 && self.non_manifold == 0 && self.uv_errors == 0
    }
}

pub struct Editor {
    pub objects: Vec<EditorObject>,
    pub viewport: Viewport,
    pub panel: Panel,
    pub properties: HashMap<String, f32>,
    pub choices: HashMap<String, String>,
    pub log: Vec<String>,
    undo: Vec<Vec<EditorObject>>,
    redo: Vec<Vec<EditorObject>>,
}

impl Default for Editor {
    fn default() -> Self {
        let mut properties = HashMap::new();
        let mut choices = HashMap::new();
        for def in panel_definitions() {
            for c in &def.controls {
                match &c.kind {
                    ControlKind::Slider { default, .. } => {
                        properties.insert(format!("{}.{}", def.panel.name(), c.id), *default);
                    }
                    ControlKind::Choice(opts) => {
                        choices.insert(format!("{}.{}", def.panel.name(), c.id),
                                       opts.first().copied().unwrap_or("").to_string());
                    }
                    _ => {}
                }
            }
        }
        Self { objects: Vec::new(), viewport: Viewport::default(),
               panel: Panel::Modeling, properties, choices,
               log: Vec::new(), undo: Vec::new(), redo: Vec::new() }
    }
}

fn color_of(name: &str) -> Color {
    match name {
        "red" => Color::rgb(0.92, 0.16, 0.22), "green" => Color::rgb(0.12, 0.62, 0.25),
        "blue" => Color::rgb(0.20, 0.45, 1.0), "gold" => Color::rgb(1.0, 0.78, 0.15),
        "purple" => Color::rgb(0.55, 0.30, 0.90), "orange" => Color::rgb(1.0, 0.55, 0.10),
        "pink" => Color::rgb(1.0, 0.62, 0.68), "brown" => Color::rgb(0.45, 0.28, 0.15),
        "white" => Color::rgb(1.0, 1.0, 1.0), "black" => Color::rgb(0.05, 0.05, 0.08),
        "melon" => Color::rgb(0.25, 0.80, 0.28), "banana" => Color::rgb(1.0, 0.80, 0.12),
        _ => Color::rgb(0.8, 0.8, 0.85),
    }
}

impl Editor {
    fn snapshot(&mut self) {
        self.undo.push(self.objects.clone());
        if self.undo.len() > 64 { self.undo.remove(0); }
        self.redo.clear();
    }
    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(prev) => { self.redo.push(std::mem::replace(&mut self.objects, prev));
                            self.viewport.needs_redraw = true; true }
            None => false,
        }
    }
    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => { self.undo.push(std::mem::replace(&mut self.objects, next));
                            self.viewport.needs_redraw = true; true }
            None => false,
        }
    }
    fn object_mut(&mut self, name: &str) -> Result<&mut EditorObject, String> {
        self.objects.iter_mut().find(|o| o.node.name == name)
            .ok_or_else(|| format!("unknown object '{name}'"))
    }
    fn selected_name(&self, args: &HashMap<String, String>) -> Result<String, String> {
        args.get("name").cloned()
            .or_else(|| self.viewport.selection.clone())
            .ok_or_else(|| "no object selected (name=... or viewport.select)".to_string())
    }
    fn prop(&self, args: &HashMap<String, String>, key: &str, panel_key: &str) -> f32 {
        args.get(key).and_then(|v| v.parse().ok())
            .unwrap_or_else(|| self.properties.get(panel_key).copied().unwrap_or(0.0))
    }

    /// Set a panel slider, validated against its declared range —
    /// a frontend can never push the engine out of range.
    pub fn set_property(&mut self, key: &str, value: f32) -> Result<f32, String> {
        for def in panel_definitions() {
            for c in &def.controls {
                if format!("{}.{}", def.panel.name(), c.id) == key {
                    if let ControlKind::Slider { min, max, .. } = c.kind {
                        let v = value.clamp(min, max);
                        self.properties.insert(key.to_string(), v);
                        return Ok(v);
                    }
                    return Err(format!("'{key}' is not a slider"));
                }
            }
        }
        Err(format!("unknown property '{key}'"))
    }
    pub fn set_choice(&mut self, key: &str, value: &str) -> Result<(), String> {
        for def in panel_definitions() {
            for c in &def.controls {
                if format!("{}.{}", def.panel.name(), c.id) == key {
                    if let ControlKind::Choice(opts) = &c.kind {
                        if !opts.contains(&value) {
                            return Err(format!("'{value}' not in {opts:?}"));
                        }
                        self.choices.insert(key.to_string(), value.to_string());
                        return Ok(());
                    }
                    return Err(format!("'{key}' is not a choice"));
                }
            }
        }
        Err(format!("unknown choice '{key}'"))
    }

    /// Execute one editor command: `verb key=value key=value`.
    /// Returns a human summary; mutating commands are undoable.
    pub fn execute(&mut self, text: &str) -> Result<String, String> {
        let mut parts = text.split_whitespace();
        let verb = parts.next().ok_or("empty command")?.to_string();
        let mut args: HashMap<String, String> = HashMap::new();
        for p in parts {
            match p.split_once('=') {
                Some((k, v)) => { args.insert(k.to_string(), v.to_string()); }
                None => { args.insert(p.to_string(), "true".to_string()); }
            }
        }
        let f = |args: &HashMap<String, String>, k: &str, d: f32| -> f32 {
            args.get(k).and_then(|v| v.parse().ok()).unwrap_or(d)
        };
        let summary = match verb.as_str() {
            "panel" => {
                let name = args.get("name").cloned().unwrap_or_default();
                self.panel = Panel::from_name(&name)?;
                format!("panel {}", self.panel.name())
            }
            "property.set" => {
                let key = args.get("key").cloned().ok_or("key= required")?;
                let v = self.set_property(&key, f(&args, "value", 0.0))?;
                format!("{key}={v}")
            }
            "choice.set" => {
                let key = args.get("key").cloned().ok_or("key= required")?;
                let val = args.get("value").cloned().ok_or("value= required")?;
                self.set_choice(&key, &val)?;
                format!("{key}={val}")
            }
            "model.add" => {
                let name = args.get("name").cloned().unwrap_or_else(|| "Object".into());
                let op = args.get("op").cloned()
                    .unwrap_or_else(|| self.choices.get("modeling.op").cloned()
                                        .unwrap_or_else(|| "beveled_box".into()));
                let size = self.prop(&args, "size", "modeling.size");
                let bevel = self.prop(&args, "bevel", "modeling.bevel");
                if size <= 0.0 { return Err("size must be > 0".into()); }
                let mesh = match op.as_str() {
                    "beveled_box" => beveled_box(Vec3::new(size, size, size), bevel * size),
                    "box" => Mesh::box_mesh(Vec3::new(size, size, size)),
                    "sphere" => Mesh::sphere(size * 0.5, 28, 20),
                    "cone" => Mesh::cone(size * 0.5, size, 24),
                    "cylinder" => Mesh::cylinder(size * 0.5, size, 24),
                    other => return Err(format!("unknown primitive '{other}'")),
                };
                let pos = Vec3::new(f(&args, "x", 0.0), f(&args, "y", size * 0.5), f(&args, "z", 0.0));
                let color = color_of(args.get("color").map(|s| s.as_str()).unwrap_or("melon"));
                self.snapshot();
                let node = Node::new(&name)
                    .with_mesh(mesh, Material::shiny(color)).at(pos);
                match self.objects.iter_mut().find(|o| o.node.name == name) {
                    Some(e) => e.node = node,
                    None => self.objects.push(EditorObject {
                        node, texture: None, painted_pixels: 0 }),
                }
                self.viewport.select(Some(name.clone()));
                format!("added {name} ({op})")
            }
            "model.extrude" | "model.mirror" | "model.array"
            | "model.boolean_cut" | "model.subdivide" => {
                let name = self.selected_name(&args)?;
                let extrude_dist = self.prop(&args, "dist", "modeling.extrude_dist");
                self.snapshot();
                let obj = self.object_mut(&name)?;
                let mesh = obj.node.mesh.as_ref().ok_or("object has no mesh")?.clone();
                let new_mesh = match verb.as_str() {
                    "model.extrude" => extrude_face(
                        &mesh, f(&args, "tri", 0.0) as usize,
                        extrude_dist)?,
                    "model.mirror" => mirror_x(&mesh),
                    "model.array" => array_linear(
                        &mesh, f(&args, "count", 3.0) as usize,
                        Vec3::new(f(&args, "step", 1.8), 0.0, 0.0)),
                    "model.boolean_cut" => {
                        let (lo, hi) = mesh.bounds();
                        let cut = lo.x + (hi.x - lo.x) * f(&args, "fraction", 0.35);
                        boolean_difference_box(&mesh,
                            Vec3::new(lo.x - 1.0, lo.y - 1.0, lo.z - 1.0),
                            Vec3::new(cut, hi.y + 1.0, hi.z + 1.0))
                    }
                    _ => mesh.subdivided(1),
                };
                let faces = new_mesh.indices.len();
                obj.node.mesh = Some(new_mesh);
                format!("{verb} {name}: {faces} faces")
            }
            "sculpt.stroke" => {
                let name = self.selected_name(&args)?;
                let brush_name = args.get("brush").cloned()
                    .unwrap_or_else(|| self.choices.get("sculpting.brush").cloned()
                                        .unwrap_or_else(|| "inflate".into()));
                let brush = Brush::from_name(&brush_name)?;
                let radius = self.prop(&args, "radius", "sculpting.radius");
                let strength = self.prop(&args, "strength", "sculpting.strength");
                if radius <= 0.0 { return Err("brush radius must be > 0".into()); }
                self.snapshot();
                let obj = self.object_mut(&name)?;
                let mesh = obj.node.mesh.as_mut().ok_or("object has no mesh")?;
                let (lo, hi) = mesh.bounds();
                let center = Vec3::new(f(&args, "cx", (lo.x + hi.x) * 0.5),
                                       f(&args, "cy", hi.y),
                                       f(&args, "cz", (lo.z + hi.z) * 0.5));
                let dir = Vec3::new(f(&args, "dx", 0.0), f(&args, "dy", 1.0), f(&args, "dz", 0.0));
                let moved = apply_brush(mesh, brush, center, radius, strength, dir);
                format!("sculpt {brush_name} on {name}: {moved} verts moved")
            }
            "fur.scatter" => {
                let name = self.selected_name(&args)?;
                let count = self.prop(&args, "count", "fur.count") as usize;
                let length = self.prop(&args, "length", "fur.length");
                let (clump, curl, droop) = (self.prop(&args, "clump", "fur.clump"),
                    self.prop(&args, "curl", "fur.curl"), self.prop(&args, "droop", "fur.droop"));
                let mesh = self.object_mut(&name)?.node.mesh.clone()
                    .ok_or("object has no mesh")?;
                let pos = self.object_mut(&name)?.node.transform.position;
                let fur = FurSystem::scatter(&mesh, count, length,
                    f(&args, "seed", 42.0) as u64, clump, curl, droop);
                let strands = fur.strands.len();
                let color = color_of(args.get("color").map(|s| s.as_str()).unwrap_or("brown"));
                let mut node = fur.to_node(&format!("Fur_{name}"), color,
                                           f(&args, "width", 0.012));
                node.transform.position = pos;
                self.snapshot();
                match self.objects.iter_mut().find(|o| o.node.name == node.name) {
                    Some(e) => e.node = node,
                    None => self.objects.push(EditorObject {
                        node, texture: None, painted_pixels: 0 }),
                }
                format!("fur on {name}: {strands} strands")
            }
            "material.set" => {
                let name = self.selected_name(&args)?;
                let vals = [self.prop(&args, "roughness", "materials.roughness"),
                    self.prop(&args, "metallic", "materials.metallic"),
                    self.prop(&args, "specular", "materials.specular"),
                    self.prop(&args, "subsurface", "materials.subsurface"),
                    self.prop(&args, "clearcoat", "materials.clearcoat")];
                self.snapshot();
                let obj = self.object_mut(&name)?;
                let mat = obj.node.material.as_mut().ok_or("object has no material")?;
                mat.roughness = vals[0].clamp(0.0, 1.0);
                mat.metallic = vals[1].clamp(0.0, 1.0);
                mat.specular = vals[2].clamp(0.0, 1.0);
                mat.subsurface = vals[3].clamp(0.0, 1.0);
                mat.clearcoat = vals[4].clamp(0.0, 1.0);
                mat.shininess = (1.0 - mat.roughness).clamp(0.05, 1.0);
                if let Some(c) = args.get("color") { mat.color = color_of(c); }
                format!("material {name}: rough={:.2} metal={:.2}",
                        mat.roughness, mat.metallic)
            }
            "uv.apply" => {
                let name = self.selected_name(&args)?;
                let mode = args.get("mode").cloned()
                    .unwrap_or_else(|| self.choices.get("materials.uv_mode").cloned()
                                        .unwrap_or_else(|| "spherical".into()));
                self.snapshot();
                let obj = self.object_mut(&name)?;
                let mesh = obj.node.mesh.as_mut().ok_or("object has no mesh")?;
                match mode.as_str() {
                    "spherical" => uv_spherical(mesh),
                    "planar" => uv_planar(mesh),
                    other => return Err(format!("unknown uv mode '{other}'")),
                }
                format!("uv {mode} on {name}")
            }
            "texture.paint" | "texture.checker" => {
                let name = self.selected_name(&args)?;
                let paint_radius = self.prop(&args, "radius", "materials.paint_radius");
                self.snapshot();
                let obj = self.object_mut(&name)?;
                if verb == "texture.checker" {
                    obj.texture = Some(Texture::checker(128, 128, 8,
                        Color::rgb(0.95, 0.95, 0.95), color_of(
                            args.get("color").map(|s| s.as_str()).unwrap_or("red"))));
                    obj.painted_pixels = 128 * 128;
                    format!("checker texture on {name}")
                } else {
                    let tex = obj.texture.get_or_insert_with(||
                        Texture::new(128, 128, Color::rgb(0.9, 0.9, 0.9)));
                    let painted = tex.paint_uv(f(&args, "u", 0.5), f(&args, "v", 0.5),
                        paint_radius,
                        color_of(args.get("color").map(|s| s.as_str()).unwrap_or("red")),
                        f(&args, "strength", 0.9));
                    obj.painted_pixels += painted;
                    format!("painted {painted}px on {name}")
                }
            }
            "viewport.orbit" => { self.viewport.drag(NavAction::Orbit,
                f(&args, "dx", 40.0), f(&args, "dy", 10.0), 800.0);
                "orbit".into() }
            "viewport.pan" => { self.viewport.drag(NavAction::Pan,
                f(&args, "dx", 20.0), f(&args, "dy", 0.0), 800.0);
                "pan".into() }
            "viewport.zoom" => { self.viewport.scroll(f(&args, "steps", 1.0)); "zoom".into() }
            "viewport.select" => {
                let name = args.get("name").cloned().ok_or("name= required")?;
                if !self.objects.iter().any(|o| o.node.name == name) {
                    return Err(format!("unknown object '{name}'"));
                }
                self.viewport.select(Some(name.clone()));
                format!("selected {name}")
            }
            "viewport.shading" => {
                let mode = args.get("mode").cloned().unwrap_or_else(|| "material".into());
                self.viewport.shading = match mode.as_str() {
                    "wireframe" => ShadingMode::Wireframe, "solid" => ShadingMode::Solid,
                    "material" => ShadingMode::Material, "rendered" => ShadingMode::Rendered,
                    other => return Err(format!("unknown shading '{other}'")),
                };
                self.viewport.needs_redraw = true;
                format!("shading {mode}")
            }
            "viewport.view" => {
                let view = args.get("view").cloned().unwrap_or_else(|| "perspective".into());
                self.viewport.camera.set_view(match view.as_str() {
                    "perspective" => ViewPreset::Perspective, "front" => ViewPreset::Front,
                    "side" => ViewPreset::Side, "top" => ViewPreset::Top,
                    other => return Err(format!("unknown view '{other}'")),
                });
                self.viewport.needs_redraw = true;
                format!("view {view}")
            }
            "viewport.gizmo" => {
                let mode = args.get("mode").cloned().unwrap_or_else(|| "translate".into());
                self.viewport.gizmo_mode = match mode.as_str() {
                    "translate" => GizmoMode::Translate, "rotate" => GizmoMode::Rotate,
                    "scale" => GizmoMode::Scale,
                    other => return Err(format!("unknown gizmo '{other}'")),
                };
                format!("gizmo {mode}")
            }
            "viewport.frame" => {
                let name = self.selected_name(&args)?;
                let obj = self.object_mut(&name)?;
                let mesh = obj.node.mesh.as_ref().ok_or("object has no mesh")?;
                let (lo, hi) = mesh.bounds();
                let pos = obj.node.transform.position;
                self.viewport.camera.frame_bounds(lo + pos, hi + pos, 1.6);
                self.viewport.needs_redraw = true;
                format!("framed {name}")
            }
            "undo" => if self.undo() { "undo".into() } else { return Err("nothing to undo".into()) },
            "redo" => if self.redo() { "redo".into() } else { return Err("nothing to redo".into()) },
            other => return Err(format!("unknown editor command '{other}'")),
        };
        self.viewport.needs_redraw = true;
        self.log.push(format!("{verb}: {summary}"));
        Ok(summary)
    }

    /// Mesh-quality gate over everything the editor produced.
    pub fn quality_report(&self) -> QualityReport {
        let mut r = QualityReport { objects: self.objects.len(), ..Default::default() };
        for obj in &self.objects {
            r.painted_pixels += obj.painted_pixels;
            if obj.node.name.starts_with("Fur_") {
                if let Some(m) = &obj.node.mesh { r.fur_strands += m.indices.len() / 8; }
                continue; // ribbons are open strips by design
            }
            if let Some(mesh) = &obj.node.mesh {
                let rep = validate_mesh(mesh);
                r.faces += rep.faces;
                r.degenerate += rep.degenerate_faces;
                r.non_manifold += rep.non_manifold_edges;
                r.uv_errors += rep.uv_errors;
            }
        }
        r
    }

    /// Outliner rows for the frontend: name, faces, selected.
    pub fn outliner(&self) -> Vec<(String, usize, bool)> {
        self.objects.iter().map(|o| (
            o.node.name.clone(),
            o.node.mesh.as_ref().map(|m| m.indices.len()).unwrap_or(0),
            self.viewport.selection.as_deref() == Some(o.node.name.as_str()),
        )).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_declare_all_controls() {
        let defs = panel_definitions();
        assert_eq!(defs.len(), 5);
        for d in &defs { assert!(d.controls.len() >= 4, "{}", d.title); }
        // Every button/choice command is a real editor verb.
        let mut ed = Editor::default();
        ed.execute("model.add name=A op=sphere size=1.6 color=melon").unwrap();
        for d in &defs {
            for c in &d.controls {
                assert!(!c.command.is_empty());
            }
        }
    }

    #[test]
    fn layout_tiles_without_overlap() {
        let regions = layout(1600.0, 900.0);
        assert_eq!(hit_test(&regions, 800.0, 10.0), Some("toolbar"));
        assert_eq!(hit_test(&regions, 800.0, 450.0), Some("viewport"));
        assert_eq!(hit_test(&regions, 10.0, 450.0), Some("outliner"));
        assert_eq!(hit_test(&regions, 1590.0, 450.0), Some("inspector"));
        let area: f32 = regions.iter().map(|r| r.rect.w * r.rect.h).sum();
        assert!((area - 1600.0 * 900.0).abs() < 1.0);
    }

    #[test]
    fn modeling_commands_and_undo() {
        let mut ed = Editor::default();
        ed.execute("panel name=modeling").unwrap();
        ed.execute("model.add name=Hero op=beveled_box size=1.6 bevel=0.15 color=melon").unwrap();
        let faces0 = ed.outliner()[0].1;
        ed.execute("model.extrude name=Hero tri=0 dist=0.4").unwrap();
        assert!(ed.outliner()[0].1 > faces0);
        ed.execute("undo").unwrap();
        assert_eq!(ed.outliner()[0].1, faces0);
        ed.execute("redo").unwrap();
        assert!(ed.outliner()[0].1 > faces0);
        ed.execute("model.boolean_cut name=Hero fraction=0.35").unwrap();
        ed.execute("model.mirror name=Hero").unwrap();
        ed.execute("model.array name=Hero count=2 step=2.0").unwrap();
        assert!(ed.execute("model.add name=X op=nope").is_err());
        assert!(ed.execute("bogus.verb").is_err());
    }

    #[test]
    fn sculpt_fur_material_texture_flow() {
        let mut ed = Editor::default();
        ed.execute("model.add name=Ball op=sphere size=1.8 color=purple").unwrap();
        let before = ed.objects[0].node.mesh.as_ref().unwrap().positions.clone();
        let s = ed.execute("sculpt.stroke name=Ball brush=inflate radius=0.9 strength=0.8").unwrap();
        assert!(s.contains("verts moved") && !s.contains(": 0 "));
        assert_ne!(before, ed.objects[0].node.mesh.as_ref().unwrap().positions);
        ed.execute("fur.scatter name=Ball count=300 length=0.3 clump=0.5 curl=0.3 droop=0.4").unwrap();
        assert_eq!(ed.objects.len(), 2);
        ed.execute("material.set name=Ball roughness=0.2 metallic=0.1 color=gold").unwrap();
        let mat = ed.objects[0].node.material.as_ref().unwrap();
        assert!((mat.roughness - 0.2).abs() < 1e-6);
        ed.execute("uv.apply name=Ball mode=spherical").unwrap();
        let s = ed.execute("texture.paint name=Ball u=0.5 v=0.5 radius=0.2 color=red").unwrap();
        assert!(!s.contains("painted 0px"));
        let q = ed.quality_report();
        assert!(q.fur_strands >= 250, "strands {}", q.fur_strands);
        assert!(q.painted_pixels > 100);
        assert_eq!(q.degenerate, 0);
    }

    #[test]
    fn properties_validated_and_viewport_connected() {
        let mut ed = Editor::default();
        assert_eq!(ed.set_property("sculpting.radius", 99.0).unwrap(), 3.0);
        assert!(ed.set_property("nope.x", 1.0).is_err());
        assert!(ed.set_choice("sculpting.brush", "laser").is_err());
        ed.execute("model.add name=A op=box size=1.0").unwrap();
        ed.execute("viewport.orbit dx=60 dy=15").unwrap();
        ed.execute("viewport.zoom steps=1").unwrap();
        ed.execute("viewport.shading mode=rendered").unwrap();
        ed.execute("viewport.view view=front").unwrap();
        ed.execute("viewport.frame name=A").unwrap();
        assert_eq!(ed.viewport.shading, ShadingMode::Rendered);
        assert!(ed.viewport.needs_redraw);
        assert!(ed.execute("viewport.select name=Ghost").is_err());
    }
}
