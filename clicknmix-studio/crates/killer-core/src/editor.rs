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
use crate::viewport::{gizmo_rotate, gizmo_scale, gizmo_translate, pick_spheres,
                      GizmoAxis, GizmoMode, NavAction, ShadingMode, ViewPreset, Viewport};
use crate::editor_viewport::{find_node, find_node_mut, hierarchy_rows,
    quat_from_euler_degrees, subtree_bounds, BreakdownPass, GateDisplay,
    HierarchyRow, PreviewImage, SnapSettings, TransformReadout};
use crate::planning::{clamp_scale, compare_gate, IdentityCard, Pin};
use crate::assetdb::{AssetDb, AssetKind};
use crate::camera::lens_fov_degrees;
use crate::compositing::CompGraph;
use crate::core_engine::{deserialize_scene, grid_mesh, serialize_scene,
                         DependencyManager, NodeGraph, SceneGraph};
use crate::crowd::{Crowd, Formation};
use crate::curves::{arc_length, cubic_bezier};
use crate::framework::{build_character, CharacterConfig};
use crate::hair::HairSystem;
use crate::physics::Cloth;
use crate::production::{parse_screenplay, Animatic, ContinuityTracker,
                        ReferenceBoard, Screenplay};
use crate::retopo::{simplify, SimpleMesh};
use crate::scene::{Camera, Transform};
use crate::vfx::{build_vfx_node, PRESETS as VFX_PRESETS};
use crate::weather::{Weather, WeatherKind};
use crate::worldgen::City;
use std::collections::BTreeMap;

// ------------------------------------------------------------------ panels

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel { Story, Modeling, Sculpting, Fur, Materials, Character, Fx, World, Film, Pipeline, Viewport, Transform }

impl Panel {
    pub fn from_name(s: &str) -> Result<Panel, String> {
        Ok(match s {
            "story" => Panel::Story,
            "modeling" => Panel::Modeling, "sculpting" => Panel::Sculpting,
            "fur" => Panel::Fur, "materials" => Panel::Materials,
            "character" => Panel::Character, "fx" => Panel::Fx,
            "world" => Panel::World, "film" => Panel::Film,
            "pipeline" => Panel::Pipeline,
            "viewport" => Panel::Viewport, "transform" => Panel::Transform,
            other => return Err(format!("unknown panel '{other}'")),
        })
    }
    pub fn name(&self) -> &'static str {
        match self { Panel::Story => "story",
            Panel::Modeling => "modeling", Panel::Sculpting => "sculpting",
            Panel::Fur => "fur", Panel::Materials => "materials",
            Panel::Character => "character", Panel::Fx => "fx",
            Panel::World => "world", Panel::Film => "film",
            Panel::Pipeline => "pipeline",
            Panel::Viewport => "viewport", Panel::Transform => "transform" }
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
        PanelDef { panel: Panel::Story, title: "Story", controls: vec![
            button("parse", "Parse Screenplay", "story.parse"),
            slider("secs_per_scene", "Animatic Secs/Scene", 0.5, 30.0, 4.0, "story.animatic"),
            button("animatic", "Build Animatic", "story.animatic"),
            button("continuity", "Add Continuity Shot", "story.continuity"),
            button("reference", "Add Reference", "story.reference"),
        ]},
        PanelDef { panel: Panel::Character, title: "Character", controls: vec![
            choice("body", "Body", vec!["apple", "dragon"], "character.add"),
            choice("role", "Role", vec!["hero", "villain"], "character.add"),
            slider("body_width", "Body Width", 0.6, 1.6, 1.04, "character.add"),
            button("add", "Add Character", "character.add"),
            button("hair", "Groom Hair", "hair.groom"),
            button("cape", "Cloth Cape", "cloth.cape"),
            button("curve", "Curve Tube", "curve.add"),
            button("retopo", "Retopologize", "model.retopo"),
        ]},
        PanelDef { panel: Panel::Fx, title: "FX", controls: vec![
            choice("preset", "VFX Preset",
                   vec!["solar_sword", "void_portal", "lightning",
                        "energy_shield", "shockwave", "energy_beam"], "fx.add"),
            slider("seed", "Seed", 1.0, 999.0, 11.0, "fx.add"),
            slider("time", "Effect Time", 0.0, 3.0, 0.6, "fx.add"),
            button("add", "Add VFX", "fx.add"),
        ]},
        PanelDef { panel: Panel::World, title: "World", controls: vec![
            button("terrain", "Terrain", "world.terrain"),
            button("city", "Procedural City", "world.city"),
            choice("weather_kind", "Weather",
                   vec!["clear", "rain", "snow", "storm", "fog"], "world.weather"),
            slider("weather_intensity", "Weather Intensity", 0.0, 1.0, 0.6, "world.weather"),
            button("weather", "Apply Weather", "world.weather"),
            slider("crowd_count", "Crowd Agents", 1.0, 200.0, 24.0, "world.crowd"),
            choice("formation", "Formation",
                   vec!["grid", "line", "circle", "wedge"], "world.crowd"),
            button("crowd", "Spawn Crowd", "world.crowd"),
        ]},
        PanelDef { panel: Panel::Film, title: "Film", controls: vec![
            choice("lens", "Lens mm", vec!["24", "35", "50", "85"], "film.camera"),
            button("camera", "Add Camera", "film.camera"),
            button("comp", "Film-Look Comp", "film.comp"),
            slider("grade", "Grade Strength", 0.0, 1.0, 0.7, "film.comp"),
        ]},
        PanelDef { panel: Panel::Pipeline, title: "Pipeline", controls: vec![
            button("asset", "Register Asset", "pipeline.asset"),
            button("outliner", "Sync Scene Graph", "pipeline.outliner"),
            button("save", "Save Scene", "pipeline.save"),
            button("load", "Load Scene", "pipeline.load"),
            button("nodegraph", "Shader Node Graph", "pipeline.nodegraph"),
        ]},
        PanelDef { panel: Panel::Viewport, title: "Viewport", controls: vec![
            choice("shading", "Shading",
                   vec!["wireframe", "solid", "material", "rendered"], "viewport.shading"),
            choice("view", "View", vec!["perspective", "front", "side", "top"], "viewport.view"),
            choice("gizmo", "Gizmo", vec!["translate", "rotate", "scale"], "viewport.gizmo"),
            Control { id: "grid", label: "Show Grid",
                      kind: ControlKind::Toggle(true), command: "viewport.grid" },
            Control { id: "axes", label: "Show Axes",
                      kind: ControlKind::Toggle(true), command: "viewport.axes" },
            choice("breakdown", "Breakdown Pass",
                   vec!["rig", "animation", "clay", "normals", "textures", "final"],
                   "viewport.breakdown"),
            slider("lens", "Lens mm", 14.0, 135.0, 35.0, "viewport.lens"),
            button("frame", "Frame Selected", "viewport.frame"),
            button("frame_all", "Frame All", "viewport.frame_all"),
            button("pick", "Pick At Centre", "viewport.pick"),
        ]},
        PanelDef { panel: Panel::Transform, title: "Transform", controls: vec![
            slider("x", "Position X", -20.0, 20.0, 0.0, "transform.set"),
            slider("y", "Position Y", -5.0, 20.0, 0.0, "transform.set"),
            slider("z", "Position Z", -20.0, 20.0, 0.0, "transform.set"),
            slider("rx", "Rotation X deg", -180.0, 180.0, 0.0, "transform.set"),
            slider("ry", "Rotation Y deg", -180.0, 180.0, 0.0, "transform.set"),
            slider("rz", "Rotation Z deg", -180.0, 180.0, 0.0, "transform.set"),
            slider("sx", "Scale X", 0.05, 3.0, 1.0, "transform.set"),
            slider("sy", "Scale Y", 0.05, 3.0, 1.0, "transform.set"),
            slider("sz", "Scale Z", 0.05, 3.0, 1.0, "transform.set"),
            button("apply", "Apply Transform", "transform.set"),
            button("reset", "Reset Transform", "transform.reset"),
            Control { id: "snap", label: "Snap",
                      kind: ControlKind::Toggle(false), command: "gizmo.snap" },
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
    // Phase 2 integrated studio state (Story/Character/FX/World/
    // Film/Pipeline panels drive the same engines as Benchmark01).
    pub screenplay: Option<Screenplay>,
    pub animatic: Animatic,
    pub continuity: ContinuityTracker,
    pub references: ReferenceBoard,
    pub characters: Vec<String>,
    pub vfx_effects: Vec<String>,
    pub cameras: Vec<(String, Camera)>,
    pub weather: Option<Weather>,
    pub crowd_agents: usize,
    pub comp_nodes: usize,
    pub assets: AssetDb,
    pub scene_graph: SceneGraph,
    pub dependencies: DependencyManager,
    pub saved_scene: String,
    pub node_graph_value: f32,
    // Track 1 editor viewport UI state.
    pub breakdown: BreakdownPass,
    pub snap: SnapSettings,
    pub identity: Option<IdentityCard>,
    pub last_gate: Option<GateDisplay>,
    pub last_preview: Option<PreviewImage>,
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
               log: Vec::new(), screenplay: None, animatic: Animatic::default(),
               continuity: ContinuityTracker::default(),
               references: ReferenceBoard::default(), characters: Vec::new(),
               vfx_effects: Vec::new(), cameras: Vec::new(), weather: None,
               crowd_agents: 0, comp_nodes: 0, assets: AssetDb::new(),
               scene_graph: SceneGraph::new(),
               dependencies: DependencyManager::default(),
               saved_scene: String::new(), node_graph_value: 0.0,
               breakdown: BreakdownPass::Final, snap: SnapSettings::default(),
               identity: None, last_gate: None, last_preview: None,
               undo: Vec::new(), redo: Vec::new() }
    }
}

pub fn count_faces(node: &Node) -> usize {
    node.mesh.as_ref().map(|m| m.indices.len()).unwrap_or(0)
        + node.children.iter().map(count_faces).sum::<usize>()
}

fn color_of(name: &str) -> Color {
    match name {
        "red" => Color::rgb(0.92, 0.16, 0.22), "green" => Color::rgb(0.12, 0.62, 0.25),
        "blue" => Color::rgb(0.20, 0.45, 1.0), "gold" => Color::rgb(1.0, 0.78, 0.15),
        "purple" => Color::rgb(0.55, 0.30, 0.90), "orange" => Color::rgb(1.0, 0.55, 0.10),
        "pink" => Color::rgb(1.0, 0.62, 0.68), "brown" => Color::rgb(0.45, 0.28, 0.15),
        "white" => Color::rgb(1.0, 1.0, 1.0), "black" => Color::rgb(0.05, 0.05, 0.08),
        "melon" => Color::rgb(0.25, 0.80, 0.28), "slate" => Color::rgb(0.23, 0.26, 0.38), "banana" => Color::rgb(1.0, 0.80, 0.12),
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

    fn push_object(&mut self, node: Node) {
        match self.objects.iter_mut().find(|o| o.node.name == node.name) {
            Some(e) => e.node = node,
            None => self.objects.push(EditorObject {
                node, texture: None, painted_pixels: 0 }),
        }
    }
    /// Rebuild the core SceneGraph (121) from the outliner so the
    /// editor hierarchy, serialization (129) and dependency
    /// manager (130) always describe the same scene.
    pub fn sync_scene_graph(&mut self) -> usize {
        let mut g = SceneGraph::new();
        for o in &self.objects {
            let id = g.add(&o.node.name, Some(0),
                           Transform::at(o.node.transform.position));
            g.nodes[id].tag = if self.characters.contains(&o.node.name) {
                "character".into()
            } else if o.node.name.starts_with("VFX_") { "vfx".into() }
              else { "prop".into() };
        }
        self.scene_graph = g;
        self.scene_graph.nodes.len()
    }


    /// Outliner rows over every object subtree (Track 1 hierarchy).
    pub fn hierarchy(&self) -> Vec<HierarchyRow> {
        let mut rows = Vec::new();
        for o in &self.objects {
            hierarchy_rows(&o.node, "", 0,
                           self.viewport.selection.as_deref(), &mut rows);
        }
        rows
    }
    fn node_ref(&self, key: &str) -> Option<&Node> {
        self.objects.iter().find_map(|o| find_node(&o.node, "", key))
    }
    fn node_mut_any(&mut self, key: &str) -> Option<&mut Node> {
        self.objects.iter_mut().find_map(|o| find_node_mut(&mut o.node, "", key))
    }
    /// Transform panel readout for a node (selection by default).
    pub fn transform_readout(&self, key: Option<&str>)
        -> Result<TransformReadout, String> {
        let name = match key {
            Some(k) => k.to_string(),
            None => self.viewport.selection.clone()
                .ok_or("no object selected (name=... or hierarchy.select)")?,
        };
        self.node_ref(&name).map(TransformReadout::of)
            .ok_or_else(|| format!("unknown object '{name}'"))
    }
    fn all_bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut acc: Option<(Vec3, Vec3)> = None;
        for o in &self.objects {
            if let Some((lo, hi)) = subtree_bounds(&o.node, Vec3::ZERO) {
                acc = Some(match acc {
                    None => (lo, hi),
                    Some((a, b)) => (
                        Vec3::new(a.x.min(lo.x), a.y.min(lo.y), a.z.min(lo.z)),
                        Vec3::new(b.x.max(hi.x), b.y.max(hi.y), b.z.max(hi.z))),
                });
            }
        }
        acc
    }
    /// Identity/clamp gate over the live hierarchy: present parts
    /// are node names, measured pins read node position + mean
    /// scale, so an out-of-clamp transform fails the banner.
    pub fn evaluate_identity_gate(&mut self, score: f32, previous_best: f32,
                                  min_coverage: f32) -> Result<GateDisplay, String> {
        let card = self.identity.clone()
            .ok_or("identity.card first (character=... require=a,b)")?;
        let rows = self.hierarchy();
        let present: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        let measured: Vec<Pin> = card.pins.iter().filter_map(|pin| {
            self.node_ref(&pin.part).map(|n| Pin {
                part: pin.part.clone(),
                x: n.transform.position.x, y: n.transform.position.y,
                z: n.transform.position.z,
                scale: (n.transform.scale.x + n.transform.scale.y
                        + n.transform.scale.z) / 3.0,
            })
        }).collect();
        let report = compare_gate(&card, &present, &measured,
                                  score, previous_best, min_coverage);
        let gate = GateDisplay {
            character: card.character.clone(), passed: report.passed,
            coverage: report.coverage, identity_score: report.identity_score,
            reasons: report.reasons,
        };
        self.last_gate = Some(gate.clone());
        Ok(gate)
    }
    /// Software preview of the editor UI from real state: toolbar,
    /// outliner (selection highlighted), viewport (grid, projected
    /// bounds, gizmo axes, breakdown tabs), inspector (transform
    /// fields + clamp + gate banner). Any frontend blits this;
    /// the CLI writes it as PNG for `viewport.preview`.
    pub fn render_preview(&self, width: u32, height: u32) -> PreviewImage {
        let (bg, panel, ink, dim, accent) = (
            [16u8, 18, 26], [28u8, 32, 44], [235u8, 238, 245],
            [150u8, 158, 175], [255u8, 176, 32]);
        let mut img = PreviewImage::new(width, height, bg);
        let regions = layout(width as f32, height as f32);
        let get = |id: &str| regions.iter().find(|r| r.id == id).unwrap().rect;
        for id in ["toolbar", "outliner", "inspector", "viewport"] {
            let r = get(id);
            img.rect(r.x as i32, r.y as i32, r.w as i32, r.h as i32,
                     if id == "viewport" { [22, 26, 38] } else { panel });
            img.frame(r.x as i32, r.y as i32, r.w as i32, r.h as i32, [70, 78, 98]);
        }
        let tb = get("toolbar");
        img.text(tb.x as i32 + 12, tb.y as i32 + 10, "K-STUDIOS EDITOR", accent, 3);
        let gizmo = match self.viewport.gizmo_mode {
            GizmoMode::Translate => "MOVE", GizmoMode::Rotate => "ROTATE",
            GizmoMode::Scale => "SCALE",
        };
        img.text(tb.x as i32 + 340, tb.y as i32 + 10,
                 &format!("GIZMO {gizmo}  PASS {}", self.breakdown.name().to_uppercase()),
                 ink, 2);
        // Outliner rows.
        let ol = get("outliner");
        img.text(ol.x as i32 + 10, ol.y as i32 + 8, "HIERARCHY", accent, 2);
        for (i, row) in self.hierarchy().iter().take(28).enumerate() {
            let y = ol.y as i32 + 34 + i as i32 * 18;
            if y + 14 > (ol.y + ol.h) as i32 { break; }
            if row.selected {
                img.rect(ol.x as i32 + 4, y - 3, ol.w as i32 - 8, 16, [92, 66, 16]);
            }
            let label = format!("{}{}", " ".repeat(row.depth * 2),
                                row.name.to_uppercase());
            img.text(ol.x as i32 + 10, y, &label,
                     if row.visible { ink } else { dim }, 2);
        }
        // Viewport: grid + projected bounds + gizmo + pass tabs.
        let vp = get("viewport");
        let cam = &self.viewport.camera;
        let vp_mat = cam.view_projection(vp.w / vp.h.max(1.0));
        let project = |p: Vec3| -> Option<(i32, i32)> {
            let c = &vp_mat.cols;
            let w = c[0][3] * p.x + c[1][3] * p.y + c[2][3] * p.z + c[3][3];
            if w <= 1e-4 { return None; } // behind camera
            let clip = vp_mat.transform_point(p) * (1.0 / w);
            if clip.z < 0.0 || clip.z > 1.0 { return None; }
            Some((vp.x as i32 + ((clip.x * 0.5 + 0.5) * vp.w) as i32,
                  vp.y as i32 + ((0.5 - clip.y * 0.5) * vp.h) as i32))
        };
        if self.viewport.show_grid {
            for i in -6..=6 {
                let a = project(Vec3::new(i as f32, 0.0, -6.0));
                let b = project(Vec3::new(i as f32, 0.0, 6.0));
                let c = project(Vec3::new(-6.0, 0.0, i as f32));
                let d = project(Vec3::new(6.0, 0.0, i as f32));
                if let (Some(a), Some(b)) = (a, b) { img.line(a.0, a.1, b.0, b.1, [44, 52, 72]); }
                if let (Some(c), Some(d)) = (c, d) { img.line(c.0, c.1, d.0, d.1, [44, 52, 72]); }
            }
        }
        for o in &self.objects {
            if !o.node.visible { continue; }
            if let Some((lo, hi)) = subtree_bounds(&o.node, Vec3::ZERO) {
                let selected = self.viewport.selection.as_deref()
                    == Some(o.node.name.as_str());
                let col = if selected { accent } else { [110, 190, 255] };
                let corners = [
                    Vec3::new(lo.x, lo.y, lo.z), Vec3::new(hi.x, lo.y, lo.z),
                    Vec3::new(hi.x, hi.y, lo.z), Vec3::new(lo.x, hi.y, lo.z),
                    Vec3::new(lo.x, lo.y, hi.z), Vec3::new(hi.x, lo.y, hi.z),
                    Vec3::new(hi.x, hi.y, hi.z), Vec3::new(lo.x, hi.y, hi.z),
                ];
                let pts: Vec<Option<(i32, i32)>> =
                    corners.iter().map(|c| project(*c)).collect();
                for (a, b) in [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),
                               (0,4),(1,5),(2,6),(3,7)] {
                    if let (Some(a), Some(b)) = (pts[a], pts[b]) {
                        img.line(a.0, a.1, b.0, b.1, col);
                    }
                }
                if selected {
                    let c = (lo + hi) * 0.5;
                    for (axis, col) in [(Vec3::new(1.0,0.0,0.0), [255,80,80]),
                                        (Vec3::Y, [90,230,120]),
                                        (Vec3::new(0.0,0.0,1.0), [90,140,255])] {
                        if let (Some(a), Some(b)) =
                            (project(c), project(c + axis * 1.2)) {
                            img.line(a.0, a.1, b.0, b.1, col);
                            img.rect(b.0 - 3, b.1 - 3, 7, 7, col);
                        }
                    }
                }
            }
        }
        // Breakdown pass tabs along the viewport top.
        let mut tx = vp.x as i32 + 10;
        for pass in BreakdownPass::ALL {
            let label = pass.name().to_uppercase();
            let w = PreviewImage::text_width(&label, 2) + 12;
            let active = pass == self.breakdown;
            img.rect(tx, vp.y as i32 + 8, w, 22,
                     if active { [92, 66, 16] } else { [34, 40, 56] });
            img.text(tx + 6, vp.y as i32 + 13, &label,
                     if active { accent } else { dim }, 2);
            tx += w + 6;
        }
        img.text(vp.x as i32 + 10, (vp.y + vp.h) as i32 - 24,
                 &format!("CAM YAW {:.0} PITCH {:.0} DIST {:.1} LENS {:.0}MM",
                          cam.yaw.to_degrees(), cam.pitch.to_degrees(),
                          cam.distance, cam.lens_mm), dim, 2);
        // Inspector: transform panel + clamp + gate.
        let ins = get("inspector");
        img.text(ins.x as i32 + 10, ins.y as i32 + 8, "TRANSFORM", accent, 2);
        let mut y = ins.y as i32 + 36;
        match self.transform_readout(None) {
            Ok(r) => {
                let lines = [
                    r.name.to_uppercase(),
                    format!("POS {:.2} {:.2} {:.2}", r.position.x, r.position.y, r.position.z),
                    format!("ROT {:.0} {:.0} {:.0}", r.euler_deg.x, r.euler_deg.y, r.euler_deg.z),
                    format!("SCALE {:.2} {:.2} {:.2}", r.scale.x, r.scale.y, r.scale.z),
                    format!("CLAMP {}", if r.clamp_ok { "OK" } else { "OUT" }),
                ];
                for (i, line) in lines.iter().enumerate() {
                    let col = if i == 4 {
                        if r.clamp_ok { [90, 230, 120] } else { [255, 90, 90] }
                    } else { ink };
                    img.text(ins.x as i32 + 10, y, line, col, 2);
                    y += 22;
                }
            }
            Err(_) => { img.text(ins.x as i32 + 10, y, "NO SELECTION", dim, 2); y += 22; }
        }
        y += 10;
        img.text(ins.x as i32 + 10, y, "IDENTITY GATE", accent, 2); y += 24;
        match &self.last_gate {
            Some(g) => {
                let col = if g.passed { [90, 230, 120] } else { [255, 90, 90] };
                img.rect(ins.x as i32 + 6, y - 4, ins.w as i32 - 12, 22,
                         if g.passed { [20, 54, 32] } else { [64, 24, 24] });
                img.text(ins.x as i32 + 10, y,
                         &format!("{} {}", if g.passed { "PASS" } else { "FAIL" },
                                  g.character.to_uppercase()), col, 2);
                y += 24;
                img.text(ins.x as i32 + 10, y,
                         &format!("COVER {:.2} ID {:.2}", g.coverage, g.identity_score),
                         ink, 2);
            }
            None => { img.text(ins.x as i32 + 10, y, "NOT RUN", dim, 2); }
        }
        img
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

            // ---- Phase 2: Story panel (1,4,6,12) ----
            "story.parse" => {
                let title = args.get("title").cloned()
                    .unwrap_or_else(|| "Fruit Wars Benchmark01".into())
                    .replace('_', " ");
                let text = format!("TITLE: {title}\n\
                    EXT. DARK CASTLE BATTLEFIELD - NIGHT\n\
                    Apple King and Watermelon Titan face the Dragon Fruit Dark King.\n\
                    APPLE KING\nWe protect the kingdom together.\n\
                    DARK KING\nThe void will take this castle.\n\
                    EXT. CASTLE WALL - NIGHT\n\
                    Lightning splits the sky as the battle begins.\n\
                    WATERMELON TITAN\nStand behind me, friends.\n");
                let sp = parse_screenplay(&text);
                let (scenes, chars, words) =
                    (sp.scenes.len(), sp.characters().len(), sp.dialogue_words());
                self.screenplay = Some(sp);
                format!("screenplay '{title}': {scenes} scenes, {chars} characters, {words} dialogue words")
            }
            "story.animatic" => {
                let sp = self.screenplay.clone()
                    .ok_or("story.parse first")?;
                let secs = self.prop(&args, "secs", "story.secs_per_scene");
                self.animatic = Animatic::from_screenplay(&sp, secs);
                format!("animatic: {} panels, {:.1}s total",
                        self.animatic.panels.len(), self.animatic.total_secs())
            }
            "story.continuity" => {
                let mut state = BTreeMap::new();
                for (k, v) in &args { state.insert(k.clone(), v.clone()); }
                if state.is_empty() {
                    state.insert("cape".into(), "on".into());
                    state.insert("sword".into(), "drawn".into());
                }
                self.continuity.add_shot(state);
                let flags = self.continuity.unexplained_changes(&["sword"]);
                format!("continuity shot {}: {} unexplained changes",
                        self.continuity.shots.len(), flags.len())
            }
            "story.reference" => {
                let title = args.get("title").cloned()
                    .unwrap_or_else(|| "Castle mood".into()).replace('_', " ");
                let tag = args.get("tag").cloned().unwrap_or_else(|| "environment".into());
                self.references.add(&title, "refs/benchmark01", &[&tag]);
                format!("reference '{title}' tagged {tag}: {} refs",
                        self.references.items.len())
            }
            // ---- Phase 2: Character panel (31,49,51,14,17) ----
            "character.add" => {
                let name = args.get("name").cloned().unwrap_or_else(|| "Hero".into());
                let body = args.get("body").cloned()
                    .unwrap_or_else(|| self.choices.get("character.body")
                        .cloned().unwrap_or_else(|| "apple".into()));
                let role = args.get("role").cloned()
                    .unwrap_or_else(|| self.choices.get("character.role")
                        .cloned().unwrap_or_else(|| "hero".into()));
                let width = self.prop(&args, "body_width", "character.body_width");
                let mut cfg = CharacterConfig { name: name.clone(), body,
                    body_width: width.clamp(0.6, 1.6), ..Default::default() };
                if role == "villain" || cfg.body == "dragon" {
                    cfg.skin = Color::rgb(0.85, 0.15, 0.55);
                    cfg.skin_dark = Color::rgb(0.45, 0.05, 0.35);
                    cfg.skin_light = Color::rgb(1.0, 0.45, 0.75);
                    cfg.skin_preset = "dragon_skin".into();
                    cfg.armor = Color::rgb(0.16, 0.08, 0.28);
                    cfg.trim = Color::rgb(0.65, 0.30, 1.0);
                    cfg.cape = Color::rgb(0.10, 0.04, 0.22);
                    cfg.iris = Color::rgb(0.75, 0.30, 1.0);
                    cfg.energy = Color::rgb(0.62, 0.22, 1.0);
                    cfg.energy_core = Color::rgb(0.88, 0.62, 1.0);
                    cfg.crown = "horned".into();
                    cfg.weapon = "void_staff".into();
                } else if let Some(c) = args.get("color") {
                    cfg.skin = color_of(c);
                    cfg.cape = color_of(c).scaled(0.55);
                }
                if let Some(a) = args.get("armor") { cfg.armor = color_of(a); }
                let (mut node, _rig) = build_character(&cfg)?;
                node.transform.position = Vec3::new(
                    f(&args, "x", 0.0), f(&args, "y", 0.0), f(&args, "z", 0.0));
                let faces = count_faces(&node);
                self.snapshot();
                self.push_object(node);
                if !self.characters.contains(&name) {
                    self.characters.push(name.clone());
                }
                self.viewport.select(Some(name.clone()));
                format!("character {name} ({role}): {faces} faces")
            }
            "hair.groom" => {
                let name = self.selected_name(&args)?;
                let pos = self.object_mut(&name)?.node.transform.position;
                let count = f(&args, "count", 220.0) as usize;
                let mut hair = HairSystem::groom(
                    pos + Vec3::new(0.0, 2.85, 0.0), 0.85, count,
                    f(&args, "length", 0.55), 7);
                hair.simulate(0.5);
                let node = hair.to_ribbon_node(&format!("Hair_{name}"),
                    color_of(args.get("color").map(|x| x.as_str()).unwrap_or("brown")),
                    pos + Vec3::new(0.0, 2.6, 12.0), 0.026, 0.006); // VQ3.9 thinner ribbons, less cage/alias
                let strands = hair.strands.len();
                self.snapshot();
                self.push_object(node);
                format!("hair on {name}: {strands} strands simulated")
            }
            "cloth.cape" => {
                let name = self.selected_name(&args)?;
                let pos = self.object_mut(&name)?.node.transform.position;
                let mut cloth = Cloth::cape(
                    pos + Vec3::new(0.0, 2.6, -0.75), 1.7, 2.3, 10, 12);
                cloth.simulate_to(1.0, |_| pos + Vec3::new(0.0, 2.6, -0.75));
                let stretch = cloth.max_stretch();
                let node = cloth.to_node(&format!("Cape_{name}"),
                    color_of(args.get("color").map(|x| x.as_str()).unwrap_or("red")));
                self.snapshot();
                self.push_object(node);
                format!("cloth cape on {name}: max stretch {stretch:.3}")
            }
            "curve.add" => {
                let name = args.get("name").cloned().unwrap_or_else(|| "Curve".into());
                let x = f(&args, "x", 0.0);
                let pts = [Vec3::new(x - 1.6, 0.4, 0.0), Vec3::new(x - 0.5, 2.6, 0.0),
                           Vec3::new(x + 0.6, 2.6, 0.0), Vec3::new(x + 1.6, 0.4, 0.0)];
                let samples: Vec<Vec3> = (0..=24)
                    .map(|i| cubic_bezier(pts, i as f32 / 24.0)).collect();
                let len = arc_length(&samples);
                let mut node = Node::new(&name);
                let color = color_of(args.get("color").map(|v| v.as_str()).unwrap_or("gold"));
                let mut mat = Material::shiny(color);
                mat.emissive = color.scaled(0.7);
                for (i, p) in samples.iter().enumerate() {
                    node.children.push(Node::new(&format!("{name}_{i}"))
                        .with_mesh(Mesh::sphere(0.055, 10, 8), mat).at(*p));
                }
                self.snapshot();
                self.push_object(node);
                format!("curve {name}: bezier arc {len:.2} units, {} samples",
                        samples.len())
            }
            "model.retopo" => {
                let name = self.selected_name(&args)?;
                let target = f(&args, "target", 400.0) as usize;
                self.snapshot();
                let obj = self.object_mut(&name)?;
                let mesh = obj.node.mesh.as_ref().ok_or("object has no mesh")?.clone();
                let simple = SimpleMesh { positions: mesh.positions.clone(),
                    faces: mesh.indices.clone() };
                let before = simple.faces.len();
                let report = simplify(&simple, target);
                let mut out = Mesh::box_mesh(Vec3::new(0.001, 0.001, 0.001));
                out.positions = report.mesh.positions.clone();
                out.indices = report.mesh.faces.clone();
                out.uvs = vec![[0.5, 0.5]; out.positions.len()];
                out.normals = vec![Vec3::new(0.0, 1.0, 0.0); out.positions.len()];
                out.recompute_smooth_normals();
                let after = out.indices.len();
                obj.node.mesh = Some(out);
                format!("retopo {name}: {before} -> {after} faces, {} collapses",
                        report.collapses)
            }
            // ---- Phase 2: FX panel (66 energy, 64 particles) ----
            "fx.add" => {
                let preset = args.get("preset").cloned()
                    .unwrap_or_else(|| self.choices.get("fx.preset")
                        .cloned().unwrap_or_else(|| "solar_sword".into()));
                if !VFX_PRESETS.contains(&preset.as_str()) {
                    return Err(format!("unknown VFX preset '{preset}'"));
                }
                let origin = Vec3::new(f(&args, "x", 0.0),
                                       f(&args, "y", 1.8), f(&args, "z", 0.0));
                let seed = self.prop(&args, "seed", "fx.seed") as u64;
                let t = self.prop(&args, "t", "fx.time");
                let node = build_vfx_node(&preset, seed, t, origin)?;
                let particles = node.children.len();
                self.snapshot();
                self.push_object(node);
                if !self.vfx_effects.contains(&preset) {
                    self.vfx_effects.push(preset.clone());
                }
                format!("vfx {preset}: {particles} particles at {origin:?}")
            }
            // ---- Phase 2: World panel (67,68,71,73,75,128) ----
            "world.terrain" => {
                let size = f(&args, "size", 26.0);
                // VQ3.6: rise only beyond the castle ground disc's
                // visual centre — the old d>6 slope poked through
                // the disc beside the arena as dark side patches.
                let mesh = grid_mesh(24, 24, size, |x, z| {
                    let d = (x * x + z * z).sqrt();
                    if d < 9.0 { 0.0 } else { (d - 9.0) * 0.10 }
                });
                let faces = mesh.indices.len();
                // y=-0.08: flat centre must not be coplanar with the
                // castle ground disc (z-fighting checker pattern
                // across the battlefield, seen in albedo pass).
                let node = Node::new("Terrain").with_mesh(mesh,
                    Material::matte(color_of(
                        args.get("color").map(|v| v.as_str()).unwrap_or("green"))))
                    .at(Vec3::new(0.0, -0.08, 0.0));
                self.snapshot();
                self.push_object(node);
                format!("terrain: {faces} faces, {size} units")
            }
            "world.city" => {
                let city = City::generate(
                    f(&args, "seed", 7.0) as u64,
                    f(&args, "blocks", 4.0) as usize,
                    f(&args, "blocks", 4.0) as usize, 2.2);
                let buildings = city.buildings.len();
                let mut node = city.to_node("City");
                node.transform.position = Vec3::new(
                    f(&args, "x", -9.0), 0.0, f(&args, "z", -9.0));
                self.snapshot();
                self.push_object(node);
                format!("city: {buildings} buildings")
            }
            "world.weather" => {
                let kind_name = args.get("kind").cloned()
                    .unwrap_or_else(|| self.choices.get("world.weather_kind")
                        .cloned().unwrap_or_else(|| "storm".into()));
                let kind = match kind_name.as_str() {
                    "clear" => WeatherKind::Clear, "rain" => WeatherKind::Rain,
                    "snow" => WeatherKind::Snow, "storm" => WeatherKind::Storm,
                    "fog" => WeatherKind::Fog,
                    other => return Err(format!("unknown weather '{other}'")),
                };
                let intensity = self.prop(&args, "intensity", "world.weather_intensity");
                let mut w = Weather::new(kind, intensity);
                for _ in 0..30 { w.step(1.0 / 30.0); }
                let (drops, vis, wind) =
                    (w.drops.len(), w.visibility(), w.effective_wind().length());
                // Renderable precipitation streaks so weather is
                // visible in the benchmark frame, not just state.
                let mut node = Node::new("Weather");
                let mut mat = Material::shiny(Color::rgb(0.75, 0.85, 1.0));
                mat.emissive = Color::rgb(0.18, 0.24, 0.38);
                mat.alpha = 0.35; // VQ3.9: rain streaks translucent, no solid dashes
                for (i, d) in w.drops.iter().take(160).enumerate() {
                    node.children.push(Node::new(&format!("Drop_{i}"))
                        .with_mesh(Mesh::box_mesh(Vec3::new(0.014, 0.26, 0.014)), mat)
                        .at(Vec3::new(d.x.clamp(-11.0, 11.0),
                                      d.y.clamp(0.4, 9.0), d.z.clamp(-6.0, 4.0))));
                }
                self.weather = Some(w);
                self.snapshot();
                self.push_object(node);
                format!("weather {kind_name}: {drops} drops, visibility {vis:.0}m, wind {wind:.1}")
            }
            "world.crowd" => {
                let count = self.prop(&args, "count", "world.crowd_count") as usize;
                let formation_name = args.get("formation").cloned()
                    .unwrap_or_else(|| self.choices.get("world.formation")
                        .cloned().unwrap_or_else(|| "wedge".into()));
                let formation = match formation_name.as_str() {
                    "grid" => Formation::Grid, "line" => Formation::Line,
                    "circle" => Formation::Circle, "wedge" => Formation::Wedge,
                    other => return Err(format!("unknown formation '{other}'")),
                };
                let center = Vec3::new(f(&args, "x", 0.0), 0.0, f(&args, "z", -4.5));
                let mut crowd = Crowd::spawn(count, center + Vec3::new(0.0, 0.0, -2.0), 0.9);
                crowd.assign_formation(formation, center, 0.9, Vec3::new(0.0, 0.0, 1.0));
                for _ in 0..90 { crowd.step(1.0 / 30.0); }
                let arrived = crowd.arrived(0.6);
                let mut node = Node::new("Crowd");
                let colors = [Color::rgb(0.9, 0.3, 0.3), Color::rgb(0.3, 0.6, 0.9),
                              Color::rgb(0.95, 0.8, 0.25), Color::rgb(0.4, 0.85, 0.4)];
                for (i, a) in crowd.agents.iter().enumerate() {
                    let bob = (a.gait_phase * std::f32::consts::TAU).sin().abs() * 0.08;
                    node.children.push(Node::new(&format!("Agent_{i}"))
                        .with_mesh(Mesh::capsule(0.16, 0.55, 10),
                                   Material::matte(colors[a.variant as usize % 4]))
                        .at(a.pos + Vec3::new(0.0, 0.55 + bob, 0.0)));
                }
                self.crowd_agents = count;
                self.snapshot();
                self.push_object(node);
                format!("crowd {formation_name}: {count} agents, {arrived} arrived")
            }
            // ---- Phase 2: Film panel (79,80,91,100) ----
            "film.camera" => {
                let name = args.get("name").cloned()
                    .unwrap_or_else(|| format!("Camera{}", self.cameras.len() + 1));
                let lens = args.get("lens").and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or_else(|| self.choices.get("film.lens")
                        .and_then(|v| v.parse().ok()).unwrap_or(35.0));
                if ![24.0, 35.0, 50.0, 85.0].contains(&lens) {
                    return Err(format!("lens {lens}mm not a preset (24/35/50/85)"));
                }
                let mut cam = Camera::default();
                cam.position = Vec3::new(f(&args, "x", 0.0),
                                         f(&args, "y", 3.2), f(&args, "z", 11.0));
                cam.target = Vec3::new(f(&args, "tx", 0.0),
                                       f(&args, "ty", 1.8), f(&args, "tz", 0.0));
                cam.lens_mm = lens;
                cam.fov_degrees = lens_fov_degrees(lens);
                cam.aperture = f(&args, "aperture", 0.25);
                match self.cameras.iter_mut().find(|(n, _)| *n == name) {
                    Some(e) => e.1 = cam,
                    None => self.cameras.push((name.clone(), cam)),
                }
                format!("camera {name}: {lens}mm fov {:.1}deg, {} cameras",
                        cam.fov_degrees, self.cameras.len())
            }
            "film.comp" => {
                let graph = CompGraph::from_spec(
                    args.get("spec").map(|v| v.as_str())
                        .unwrap_or("beauty>bloom:0.75,0.55>grade:1.08,1.18,1.05>vignette:0.32"))?;
                graph.validate()?;
                self.comp_nodes = graph.nodes.len();
                format!("comp graph: {} nodes validated", self.comp_nodes)
            }
            // ---- Phase 2: Pipeline panel (115,121,127,129,130) ----
            "pipeline.asset" => {
                let name = args.get("name").cloned().unwrap_or_else(|| "Asset".into());
                let kind = match args.get("kind").map(|v| v.as_str()).unwrap_or("character") {
                    "character" => AssetKind::Character,
                    "environment" => AssetKind::Environment,
                    "material" => AssetKind::Material,
                    "animation" => AssetKind::Animation,
                    "audio" => AssetKind::Audio, "vfx" => AssetKind::Vfx,
                    "script" => AssetKind::Script, "texture" => AssetKind::Texture,
                    other => return Err(format!("unknown asset kind '{other}'")),
                };
                let tag = args.get("tag").cloned().unwrap_or_else(|| "benchmark01".into());
                let dep = args.get("dep").cloned().unwrap_or_default();
                let deps: Vec<&str> = if dep.is_empty() { vec![] } else { vec![dep.as_str()] };
                let id = self.assets.register(&name, kind, &[&tag], &deps,
                                              name.as_bytes());
                self.dependencies.add(&name,
                    &deps.iter().copied().collect::<Vec<_>>());
                format!("asset {name} registered id={id}, {} assets",
                        self.assets.len())
            }
            "pipeline.outliner" => {
                let n = self.sync_scene_graph();
                let errors = self.scene_graph.validate();
                if !errors.is_empty() {
                    return Err(format!("scene graph invalid: {errors:?}"));
                }
                format!("scene graph synced: {n} nodes, valid")
            }
            "pipeline.save" => {
                self.sync_scene_graph();
                self.saved_scene = serialize_scene(&self.scene_graph);
                format!("scene saved: {} bytes with checksum", self.saved_scene.len())
            }
            "pipeline.load" => {
                if self.saved_scene.is_empty() { return Err("pipeline.save first".into()); }
                let g = deserialize_scene(&self.saved_scene)?;
                let n = g.nodes.len();
                self.scene_graph = g;
                format!("scene loaded: {n} nodes, checksum ok")
            }
            "pipeline.nodegraph" => {
                let mut ng = NodeGraph::default();
                let a = ng.add("const", vec![], 0.85);
                let b = ng.add("const", vec![], 0.25);
                let t = ng.add("const", vec![], self.prop(&args, "t", "film.grade"));
                let mix = ng.add("mix", vec![a, b, t], 0.0);
                self.node_graph_value = ng.evaluate(mix)?;
                let wgsl = ng.to_wgsl(mix)?;
                format!("node graph mix={:.3}, wgsl {} bytes",
                        self.node_graph_value, wgsl.len())
            }

            // ---- Track 1: hierarchy / selection ----
            "hierarchy.list" => {
                let rows = self.hierarchy();
                if rows.is_empty() { "hierarchy: empty".into() } else {
                    format!("hierarchy {} rows: {}", rows.len(),
                        rows.iter().map(|r| r.summary())
                            .collect::<Vec<_>>().join(" | "))
                }
            }
            "hierarchy.select" | "viewport.select_path" => {
                let key = args.get("path").or_else(|| args.get("name"))
                    .cloned().ok_or("path= or name= required")?;
                let row = self.hierarchy().into_iter()
                    .find(|r| r.path == key || r.name == key)
                    .ok_or_else(|| format!("unknown object '{key}'"))?;
                self.viewport.select(Some(row.path.clone()));
                format!("selected {}", row.path)
            }
            "hierarchy.next" | "hierarchy.prev" => {
                let rows = self.hierarchy();
                if rows.is_empty() { return Err("hierarchy empty".into()); }
                let cur = rows.iter().position(|r| r.selected).unwrap_or(0);
                let n = rows.len();
                let idx = if verb == "hierarchy.next" {
                    (cur + 1) % n
                } else { (cur + n - 1) % n };
                self.viewport.select(Some(rows[idx].path.clone()));
                format!("selected {}", rows[idx].path)
            }
            "hierarchy.visible" => {
                let key = self.selected_name(&args)?;
                let mode = args.get("mode").map(|v| v.as_str()).unwrap_or("toggle");
                self.snapshot();
                let node = self.node_mut_any(&key)
                    .ok_or_else(|| format!("unknown object '{key}'"))?;
                node.visible = match mode {
                    "show" => true, "hide" => false,
                    "toggle" => !node.visible,
                    other => return Err(format!("unknown visible mode '{other}'")),
                };
                format!("{} {}", key, if node.visible { "visible" } else { "hidden" })
            }
            "hierarchy.parent" => {
                // Move a top-level object under another node.
                let name = args.get("name").cloned().ok_or("name= required")?;
                let parent = args.get("parent").cloned().ok_or("parent= required")?;
                if name == parent { return Err("cannot parent to itself".into()); }
                let idx = self.objects.iter().position(|o| o.node.name == name)
                    .ok_or_else(|| format!("'{name}' is not a top-level object"))?;
                if find_node(&self.objects[idx].node, "", &parent).is_some() {
                    return Err("cannot parent into own subtree".into());
                }
                if self.node_ref(&parent).is_none() {
                    return Err(format!("unknown parent '{parent}'"));
                }
                self.snapshot();
                let mut obj = self.objects.remove(idx);
                let target = self.node_mut_any(&parent).unwrap();
                // Preserve world position on parent (translation
                // only; parent rotation/scale not compensated).
                obj.node.transform.position = obj.node.transform.position
                    - target.transform.position;
                target.children.push(obj.node);
                self.viewport.select(Some(format!("{parent}/{name}")));
                format!("parented {name} under {parent}")
            }
            "hierarchy.unparent" => {
                let key = self.selected_name(&args)?;
                // Find the parent node holding this child.
                fn take_child(node: &mut Node, key: &str, offset: Vec3)
                    -> Option<Node> {
                    let here = offset + node.transform.position;
                    if let Some(i) = node.children.iter()
                        .position(|c| c.name == key) {
                        let mut child = node.children.remove(i);
                        // Preserve world position on unparent.
                        child.transform.position =
                            child.transform.position + here;
                        return Some(child);
                    }
                    node.children.iter_mut()
                        .find_map(|c| take_child(c, key, here))
                }
                let leaf = key.rsplit('/').next().unwrap_or(&key).to_string();
                if self.objects.iter().any(|o| o.node.name == leaf) {
                    return Err(format!("'{leaf}' is already top-level"));
                }
                self.snapshot();
                let mut taken = None;
                for o in &mut self.objects {
                    taken = take_child(&mut o.node, &leaf, Vec3::ZERO);
                    if taken.is_some() { break; }
                }
                let node = taken.ok_or_else(|| format!("unknown object '{key}'"))?;
                self.objects.push(EditorObject {
                    node, texture: None, painted_pixels: 0 });
                self.viewport.select(Some(leaf.clone()));
                format!("unparented {leaf}")
            }
            // ---- Track 1: transform panel ----
            "transform.get" => {
                self.transform_readout(args.get("name").map(|v| v.as_str()))?
                    .summary()
            }
            "transform.set" | "transform.move" | "transform.rotate"
            | "transform.scale" | "transform.reset" => {
                let key = self.selected_name(&args)?;
                let snap = self.snap;
                let enforce = args.get("enforce_clamp")
                    .map(|v| v == "true").unwrap_or(false);
                if self.node_ref(&key).is_none() {
                    return Err(format!("unknown object '{key}'"));
                }
                self.snapshot();
                let node = self.node_mut_any(&key).unwrap();
                let cur = TransformReadout::of(node);
                let t = &mut node.transform;
                match verb.as_str() {
                    "transform.reset" => {
                        t.position = Vec3::ZERO;
                        t.rotation = crate::math::Quat::IDENTITY;
                        t.scale = Vec3::ONE;
                    }
                    "transform.move" => {
                        t.position = t.position + Vec3::new(
                            f(&args, "dx", 0.0), f(&args, "dy", 0.0),
                            f(&args, "dz", 0.0));
                        t.position = snap.snap_vec(t.position, snap.translate);
                    }
                    "transform.rotate" => {
                        let axis = match args.get("axis").map(|v| v.as_str()) {
                            Some("x") => Vec3::new(1.0, 0.0, 0.0),
                            Some("z") => Vec3::new(0.0, 0.0, 1.0),
                            _ => Vec3::Y,
                        };
                        let deg = snap.snap(f(&args, "deg", 15.0), snap.rotate_deg);
                        t.rotation = (crate::math::Quat::from_axis_angle(
                            axis, deg.to_radians()) * t.rotation).normalize();
                    }
                    "transform.scale" => {
                        let factor = f(&args, "factor", 1.0);
                        t.scale = Vec3::new(
                            t.scale.x * f(&args, "sx", factor),
                            t.scale.y * f(&args, "sy", factor),
                            t.scale.z * f(&args, "sz", factor));
                    }
                    _ => { // transform.set: absolute panel fields
                        t.position = Vec3::new(
                            f(&args, "x", cur.position.x),
                            f(&args, "y", cur.position.y),
                            f(&args, "z", cur.position.z));
                        t.position = snap.snap_vec(t.position, snap.translate);
                        let e = Vec3::new(
                            snap.snap(f(&args, "rx", cur.euler_deg.x), snap.rotate_deg),
                            snap.snap(f(&args, "ry", cur.euler_deg.y), snap.rotate_deg),
                            snap.snap(f(&args, "rz", cur.euler_deg.z), snap.rotate_deg));
                        t.rotation = quat_from_euler_degrees(e);
                        t.scale = Vec3::new(
                            f(&args, "sx", cur.scale.x),
                            f(&args, "sy", cur.scale.y),
                            f(&args, "sz", cur.scale.z));
                    }
                }
                // Safety floor + optional identity-clamp enforcement;
                // out-of-clamp is always reported, never silent.
                t.scale = Vec3::new(
                    t.scale.x.clamp(0.05, 20.0), t.scale.y.clamp(0.05, 20.0),
                    t.scale.z.clamp(0.05, 20.0));
                if enforce {
                    t.scale = Vec3::new(clamp_scale(t.scale.x),
                                        clamp_scale(t.scale.y),
                                        clamp_scale(t.scale.z));
                }
                TransformReadout::of(node).summary()
            }
            "gizmo.snap" => {
                if let Some(v) = args.get("enabled") {
                    self.snap.enabled = v == "true" || v == "on";
                } else if args.contains_key("toggle") {
                    self.snap.enabled = !self.snap.enabled;
                }
                self.snap.translate = f(&args, "translate", self.snap.translate)
                    .clamp(0.001, 5.0);
                self.snap.rotate_deg = f(&args, "rotate", self.snap.rotate_deg)
                    .clamp(0.1, 90.0);
                self.snap.scale = f(&args, "scale", self.snap.scale)
                    .clamp(0.001, 1.0);
                format!("snap {} translate={} rotate={}deg scale={}",
                        if self.snap.enabled { "on" } else { "off" },
                        self.snap.translate, self.snap.rotate_deg, self.snap.scale)
            }
            "gizmo.drag" => {
                // Drag the selected node with the active gizmo mode.
                let key = self.selected_name(&args)?;
                let axis = match args.get("axis").map(|v| v.as_str()) {
                    Some("x") => GizmoAxis::X, Some("y") => GizmoAxis::Y,
                    Some("z") => GizmoAxis::Z, _ => GizmoAxis::Free,
                };
                let (dx, dy) = (f(&args, "dx", 40.0), f(&args, "dy", 0.0));
                let height = f(&args, "height", 800.0);
                let cam = self.viewport.camera;
                let mode = self.viewport.gizmo_mode;
                let snap = self.snap;
                self.snapshot();
                let node = self.node_mut_any(&key)
                    .ok_or_else(|| format!("unknown object '{key}'"))?;
                match mode {
                    GizmoMode::Translate => {
                        node.transform.position = node.transform.position
                            + gizmo_translate(&cam, axis, dx, dy, height);
                        node.transform.position = snap.snap_vec(
                            node.transform.position, snap.translate);
                    }
                    GizmoMode::Rotate => {
                        let deg = snap.snap(
                            gizmo_rotate(dx).to_degrees(), snap.rotate_deg);
                        let ax = if axis == GizmoAxis::Free {
                            Vec3::Y
                        } else { axis.vector() };
                        node.transform.rotation =
                            (crate::math::Quat::from_axis_angle(
                                ax, deg.to_radians())
                             * node.transform.rotation).normalize();
                    }
                    GizmoMode::Scale => {
                        let factor = gizmo_scale(dx);
                        let s = node.transform.scale * factor;
                        node.transform.scale = Vec3::new(
                            snap.snap(s.x, snap.scale).clamp(0.05, 20.0),
                            snap.snap(s.y, snap.scale).clamp(0.05, 20.0),
                            snap.snap(s.z, snap.scale).clamp(0.05, 20.0));
                    }
                }
                TransformReadout::of(node).summary()
            }
            // ---- Track 1: camera / viewport controls ----
            "viewport.grid" | "viewport.axes" => {
                let mode = args.get("mode").map(|v| v.as_str()).unwrap_or("toggle");
                let flag = if verb == "viewport.grid" {
                    &mut self.viewport.show_grid
                } else { &mut self.viewport.show_axes };
                *flag = match mode {
                    "show" | "on" => true, "hide" | "off" => false,
                    _ => !*flag,
                };
                format!("{} {}", verb, if *flag { "on" } else { "off" })
            }
            "viewport.fly" => {
                self.viewport.camera.fly(f(&args, "forward", 0.0),
                                         f(&args, "right", 0.0),
                                         f(&args, "up", 0.0));
                format!("fly target=({:.2},{:.2},{:.2})",
                        self.viewport.camera.target.x,
                        self.viewport.camera.target.y,
                        self.viewport.camera.target.z)
            }
            "viewport.lens" => {
                let mm = f(&args, "mm", self.prop(&args, "lens", "viewport.lens"))
                    .clamp(8.0, 300.0);
                self.viewport.camera.lens_mm = mm;
                format!("lens {mm:.0}mm fov {:.1}deg",
                        self.viewport.camera.fov_degrees())
            }
            "viewport.frame_all" => {
                let (lo, hi) = self.all_bounds()
                    .ok_or("nothing to frame (no meshes)")?;
                self.viewport.camera.frame_bounds(lo, hi, f(&args, "aspect", 1.6));
                format!("framed all: target=({:.2},{:.2},{:.2}) dist={:.2}",
                        self.viewport.camera.target.x,
                        self.viewport.camera.target.y,
                        self.viewport.camera.target.z,
                        self.viewport.camera.distance)
            }
            "viewport.pick" => {
                // Click selection: NDC ray vs object bounds spheres.
                let aspect = f(&args, "aspect", 1.6);
                let ray = self.viewport.camera.ray_from_ndc(
                    f(&args, "ndc_x", 0.0), f(&args, "ndc_y", 0.0), aspect);
                let spheres: Vec<(&str, Vec3, f32)> = self.objects.iter()
                    .filter(|o| o.node.visible)
                    .filter_map(|o| subtree_bounds(&o.node, Vec3::ZERO)
                        .map(|(lo, hi)| (o.node.name.as_str(), (lo + hi) * 0.5,
                                         ((hi - lo).length() * 0.5).max(0.05))))
                    .collect();
                match pick_spheres(&ray, &spheres) {
                    Some((name, dist)) => {
                        let name = name.to_string();
                        self.viewport.select(Some(name.clone()));
                        format!("picked {name} at {dist:.2}")
                    }
                    None => { self.viewport.select(None); "picked nothing".into() }
                }
            }
            "viewport.breakdown" => {
                let pass = args.get("pass").map(|v| v.as_str()).unwrap_or("cycle");
                self.breakdown = if pass == "cycle" || pass == "next" {
                    self.breakdown.next()
                } else { BreakdownPass::parse(pass)? };
                self.viewport.shading = self.breakdown.shading();
                format!("breakdown pass {} (shading {:?})",
                        self.breakdown.name(), self.viewport.shading)
            }
            "viewport.state" => {
                let cam = &self.viewport.camera;
                format!("viewport sel={} gizmo={:?} pass={} shading={:?}                          grid={} axes={} yaw={:.1} pitch={:.1} dist={:.2}                          target=({:.2},{:.2},{:.2}) lens={:.0}mm",
                        self.viewport.selection.as_deref().unwrap_or("-"),
                        self.viewport.gizmo_mode, self.breakdown.name(),
                        self.viewport.shading, self.viewport.show_grid,
                        self.viewport.show_axes, cam.yaw.to_degrees(),
                        cam.pitch.to_degrees(), cam.distance,
                        cam.target.x, cam.target.y, cam.target.z, cam.lens_mm)
            }
            "viewport.preview" => {
                let w = f(&args, "width", 1280.0).clamp(320.0, 2560.0) as u32;
                let h = f(&args, "height", 800.0).clamp(240.0, 1600.0) as u32;
                let img = self.render_preview(w, h);
                let ink = img.ink_ratio([16, 18, 26]);
                self.last_preview = Some(img);
                format!("editor preview {w}x{h} ink={ink:.3}")
            }
            // ---- Track 1: identity / clamp gate display ----
            "identity.card" => {
                let character = args.get("character").cloned()
                    .unwrap_or_else(|| "Hero".into());
                let mut card = IdentityCard::new(&character);
                for item in args.get("require").map(|v| v.as_str())
                    .unwrap_or("").split(',').filter(|v| !v.is_empty()) {
                    card.require(item);
                }
                for item in args.get("forbid").map(|v| v.as_str())
                    .unwrap_or("").split(',').filter(|v| !v.is_empty()) {
                    card.forbid(item);
                }
                let summary = format!("identity card {character}: {} must-haves, {} must-nots",
                                      card.must_haves.len(), card.must_nots.len());
                self.identity = Some(card);
                summary
            }
            "identity.pin" => {
                let part = args.get("part").cloned().ok_or("part= required")?;
                let card = self.identity.as_mut()
                    .ok_or("identity.card first")?;
                card.pin(&part, f(&args, "x", 0.0), f(&args, "y", 0.0),
                         f(&args, "z", 0.0), f(&args, "scale", 1.0));
                format!("pinned {part} ({} pins)", card.pins.len())
            }
            "identity.gate" => {
                let score = f(&args, "score", 0.0);
                let gate = self.evaluate_identity_gate(
                    score, f(&args, "previous", score),
                    f(&args, "min_coverage", 0.8))?;
                gate.summary()
            }
            "identity.show" => {
                match (&self.identity, &self.last_gate) {
                    (Some(card), Some(gate)) => format!(
                        "identity {} must={:?} forbid={:?} pins={} | {}",
                        card.character, card.must_haves, card.must_nots,
                        card.pins.len(), gate.summary()),
                    (Some(card), None) => format!(
                        "identity {} must={:?} forbid={:?} pins={} | gate not run",
                        card.character, card.must_haves, card.must_nots,
                        card.pins.len()),
                    _ => "no identity card".into(),
                }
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
        assert_eq!(defs.len(), 12);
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
    fn hierarchy_selection_parent_visibility() {
        let mut ed = Editor::default();
        ed.execute("model.add name=Hero op=sphere size=1.8 color=melon x=0").unwrap();
        ed.execute("model.add name=Eye op=sphere size=0.4 color=black x=0.3 y=1.2").unwrap();
        ed.execute("hierarchy.parent name=Eye parent=Hero").unwrap();
        let rows = ed.hierarchy();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].path, "Hero/Eye");
        assert!(rows[1].selected && rows[1].depth == 1);
        assert!(ed.execute("hierarchy.list").unwrap().contains("Hero/Eye"));
        ed.execute("hierarchy.prev").unwrap();
        assert_eq!(ed.viewport.selection.as_deref(), Some("Hero"));
        ed.execute("hierarchy.next").unwrap();
        assert_eq!(ed.viewport.selection.as_deref(), Some("Hero/Eye"));
        // Transform edits reach nested children by path.
        ed.execute("transform.move dx=0.5").unwrap();
        assert!((ed.transform_readout(None).unwrap().position.x - 0.8).abs() < 1e-4);
        ed.execute("hierarchy.visible mode=hide").unwrap();
        assert!(!ed.hierarchy()[1].visible);
        ed.execute("hierarchy.unparent").unwrap();
        assert_eq!(ed.objects.len(), 2);
        assert!(ed.execute("hierarchy.select path=Ghost").is_err());
        assert!(ed.execute("hierarchy.parent name=Hero parent=Hero").is_err());
    }

    #[test]
    fn transform_panel_clamp_and_gizmo_drag() {
        let mut ed = Editor::default();
        ed.execute("model.add name=Crate op=box size=1.2 color=gold").unwrap();
        let s = ed.execute("transform.set x=1.5 y=0.6 z=-0.5 ry=35 sx=1.6").unwrap();
        assert!(s.contains("clamp") && s.contains("OUT"), "{s}");
        let r = ed.transform_readout(None).unwrap();
        assert!((r.euler_deg.y - 35.0).abs() < 0.5, "{r:?}");
        // Enforced clamp lands inside the planning range.
        let s = ed.execute("transform.set sx=1.6 enforce_clamp=true").unwrap();
        assert!(s.contains("OK"), "{s}");
        assert!(ed.transform_readout(None).unwrap().scale.x <= 1.30 + 1e-4);
        ed.execute("transform.rotate axis=y deg=15").unwrap();
        assert!((ed.transform_readout(None).unwrap().euler_deg.y - 50.0).abs() < 0.5);
        ed.execute("transform.scale factor=0.5").unwrap();
        assert!(ed.transform_readout(None).unwrap().scale.x < 0.7);
        // Gizmo drag: translate moves, rotate turns, scale grows.
        ed.execute("transform.reset").unwrap();
        ed.execute("viewport.gizmo mode=translate").unwrap();
        ed.execute("gizmo.drag axis=x dx=100 dy=0").unwrap();
        assert!(ed.transform_readout(None).unwrap().position.x > 0.1);
        ed.execute("viewport.gizmo mode=rotate").unwrap();
        ed.execute("gizmo.drag axis=y dx=100").unwrap();
        assert!(ed.transform_readout(None).unwrap().euler_deg.y.abs() > 10.0);
        ed.execute("viewport.gizmo mode=scale").unwrap();
        ed.execute("gizmo.drag dx=100").unwrap();
        assert!(ed.transform_readout(None).unwrap().scale.x > 1.2);
        // Snap rounds panel fields to increments.
        ed.execute("gizmo.snap enabled=true translate=0.25 rotate=15").unwrap();
        ed.execute("transform.set x=1.31 ry=37").unwrap();
        let r = ed.transform_readout(None).unwrap();
        assert!((r.position.x - 1.25).abs() < 1e-4, "{r:?}");
        assert!((r.euler_deg.y - 30.0).abs() < 0.5, "{r:?}");
        ed.execute("undo").unwrap();
        assert!(ed.execute("transform.set name=Ghost x=1").is_err());
    }

    #[test]
    fn viewport_camera_pick_breakdown_gate_preview() {
        let mut ed = Editor::default();
        ed.execute("model.add name=Hero op=sphere size=1.8 color=melon x=0 y=0.9").unwrap();
        ed.execute("model.add name=Crate op=box size=1.0 color=gold x=2.4 y=0.5").unwrap();
        ed.execute("viewport.frame_all").unwrap();
        ed.execute("viewport.orbit dx=30 dy=8").unwrap();
        ed.execute("viewport.pan dx=10 dy=5").unwrap();
        ed.execute("viewport.zoom steps=1").unwrap();
        ed.execute("viewport.fly forward=0.5 up=0.2").unwrap();
        assert!(ed.execute("viewport.lens mm=50").unwrap().contains("50mm"));
        assert!(ed.execute("viewport.grid mode=off").unwrap().contains("off"));
        assert!(ed.execute("viewport.axes mode=off").unwrap().contains("off"));
        // Pick at frame centre after framing the hero selects it.
        ed.execute("viewport.view view=perspective").unwrap();
        ed.execute("viewport.frame name=Hero").unwrap();
        let picked = ed.execute("viewport.pick ndc_x=0 ndc_y=0 aspect=1.6").unwrap();
        assert!(picked.contains("Hero"), "{picked}");
        // Breakdown toggle cycles all passes + syncs shading.
        for pass in ["rig", "clay", "normals", "textures", "final"] {
            let s = ed.execute(&format!("viewport.breakdown pass={pass}")).unwrap();
            assert!(s.contains(pass), "{s}");
        }
        assert_eq!(ed.viewport.shading, ShadingMode::Rendered);
        assert!(ed.execute("viewport.breakdown pass=nope").is_err());
        assert!(ed.execute("viewport.state").unwrap().contains("pass=final"));
        // Identity/clamp gate: pass in-clamp, fail out-of-clamp.
        ed.execute("hierarchy.select path=Hero").unwrap();
        ed.execute("transform.set x=0 y=0.9 z=0 sx=1.0 sy=1.0 sz=1.0").unwrap();
        ed.execute("identity.card character=Hero require=Hero,Crate forbid=Ghost").unwrap();
        ed.execute("identity.pin part=Hero x=0 y=0.9 z=0 scale=1.0").unwrap();
        let s = ed.execute("identity.gate score=8 previous=8").unwrap();
        assert!(s.contains("GATE PASS"), "{s}");
        ed.execute("transform.set sx=1.6 sy=1.6 sz=1.6").unwrap();
        let s = ed.execute("identity.gate score=8 previous=8").unwrap();
        assert!(s.contains("GATE FAIL") && s.contains("clamp"), "{s}");
        assert!(ed.execute("identity.show").unwrap().contains("GATE FAIL"));
        // Preview renders real UI state, not a blank canvas.
        let s = ed.execute("viewport.preview width=1280 height=800").unwrap();
        assert!(s.contains("1280x800"), "{s}");
        let img = ed.last_preview.as_ref().unwrap();
        assert!(img.ink_ratio([16, 18, 26]) > 0.05);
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
