//! Stage: a scene written node by node in Killer.
//!
//! ```text
//! studio.picture(width = 1920, height = 1080, fps = 30, frames = 300)
//! let paint = studio.material("Orange", color = [0.86, 0.38, 0.16], roughness = 0.35)
//! let hero = studio.group("Hero", at = [0, 1, 0])
//! studio.object("Body", parent = hero, shape = "cube", size = 1, material = paint)
//! studio.light("Sun", at = [3, 6, 2.5], look_at = [0, 0, 0], intensity = 1.2, shadow = true)
//! studio.stage_camera("Camera", at = [3, 2, 5], look_at = [0, 0.4, 0], fov = 38)
//! ```
//!
//! Every call returns the id of what it made. The studio saves projects in this
//! form: [`StageDef::to_killer`] writes text that gives back an equal stage.

use crate::rigging;
use crate::timeline::Open;
use crate::{suggest, Result, ScriptError, Value};
use killer_core::math::{Quat, Vec3};
use killer_core::skeleton::{Capsules, Place, Rig};
pub use killer_core::timeline::{Backdrop as StageBackdrop, WorldLight as StageWorldLight};
use killer_core::timeline::{Effect, EffectKind, NodeType, Timeline};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;

/// Methods of `studio` handled here.
pub(crate) const METHODS: &[&str] = &[
    "picture",
    "backdrop",
    "world_light",
    "render_camera",
    "mesh",
    "material",
    "group",
    "object",
    "light",
    "stage_camera",
    "effect",
    "rig_node",
    "setting",
    "cycle_seconds",
    "turn_key",
    "move_key",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StageDef {
    /// Set by `studio.title(...)`.
    pub title: Option<String>,
    pub picture: Option<StagePicture>,
    pub backdrop: Option<StageBackdrop>,
    pub world_light: Option<StageWorldLight>,
    pub render_camera: Option<u64>,
    pub meshes: Vec<StageMesh>,
    pub materials: Vec<StageMaterial>,
    /// Parents come before their children; siblings keep this order.
    pub nodes: Vec<StageNode>,
    /// Clips, shots, the movie and simulated effects (see [`crate::timeline`]).
    pub timeline: Timeline,
    /// Characters (see [`crate::rigging`]).
    pub rigs: BTreeMap<String, Rig>,
    /// Bodies of the meshes with the shape [`StageShape::Capsules`].
    pub capsules: BTreeMap<u64, Capsules>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StagePicture {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frames: u32,
}

impl Default for StagePicture {
    fn default() -> Self {
        StagePicture { width: 1920, height: 1080, fps: 30, frames: 300 }
    }
}

/// World light of a new project.
const WORLD_LIGHT: StageWorldLight = StageWorldLight {
    ambient: 0.36,
    top: [0.45, 0.58, 0.80],
    horizon: [0.85, 0.88, 0.92],
    bottom: [0.24, 0.23, 0.22],
    intensity: 0.55,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StageShape {
    /// The triangles are stored next to the script (imported models).
    Stored,
    /// Generated from [`StageDef::capsules`].
    Capsules,
    Cube {
        size: f32,
    },
    Sphere {
        radius: f32,
        segments: u32,
        rings: u32,
    },
    Plane {
        size: f32,
        subdivisions: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StageMesh {
    pub id: u64,
    pub name: String,
    pub shape: StageShape,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StageMaterial {
    pub id: u64,
    pub name: String,
    pub color: [f32; 3],
    pub emissive: [f32; 3],
    /// In the order of [`SURFACE`].
    pub surface: [f32; 11],
}

/// Surface settings and their defaults.
pub const SURFACE: [(&str, f32); 11] = [
    ("roughness", 0.5),
    ("metallic", 0.0),
    ("specular", 0.5),
    ("clearcoat", 0.0),
    ("subsurface", 0.0),
    ("ao", 0.2),
    ("normal_strength", 0.0),
    ("height", 0.0),
    ("variation", 0.0),
    ("noise_scale", 6.0),
    ("seed", 0.0),
];
const COLOR: [f32; 3] = [0.72, 0.72, 0.74];

#[derive(Clone, Debug, PartialEq)]
pub struct StageNode {
    pub id: u64,
    pub name: String,
    pub parent: Option<u64>,
    pub position: [f32; 3],
    /// Quaternion x, y, z, w.
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub visible: bool,
    pub kind: StageKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StageKind {
    Group,
    Object {
        mesh: u64,
        material: u64,
    },
    Light(StageLight),
    /// Vertical field of view in degrees.
    Camera {
        fov: f32,
        near: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageLight {
    /// Light from a point instead of parallel light.
    pub point: bool,
    pub color: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
    pub specular: bool,
    pub shadow: bool,
}

impl Default for StageLight {
    fn default() -> Self {
        StageLight {
            point: false,
            color: [1.0, 0.96, 0.88],
            intensity: 1.15,
            radius: 0.06,
            specular: true,
            shadow: true,
        }
    }
}

const CAMERA: (f32, f32) = (37.8, 0.1);

// ------------------------------------------------------------ Killer -> stage

/// Arguments of one call; every argument must be used.
pub(crate) struct Args<'a> {
    pub(crate) method: &'a str,
    pub(crate) positional: std::slice::Iter<'a, Value>,
    named: Vec<(&'a str, &'a Value)>,
    asked: Vec<&'static str>,
    given: Vec<&'static str>,
}

impl<'a> Args<'a> {
    pub(crate) fn new(method: &'a str, args: &'a [Value]) -> Result<Self> {
        let first_named = args.iter().position(|a| matches!(a, Value::Named(..))).unwrap_or(args.len());
        let (positional, rest) = args.split_at(first_named);
        let mut named: Vec<(&str, &Value)> = Vec::new();
        for a in rest {
            let Value::Named(name, value) = a else {
                return Err(ScriptError(format!("{method}: unnamed values go before named ones")));
            };
            if named.iter().any(|(n, _)| n == name) {
                return Err(ScriptError(format!("{method}: '{name}' is given twice")));
            }
            named.push((name, value));
        }
        Ok(Args { method, positional: positional.iter(), named, asked: Vec::new(), given: Vec::new() })
    }

    fn fail<T>(&self, name: &str, want: &str, got: &Value) -> Result<T> {
        Err(ScriptError(format!("{}: '{name}' must be {want}, got {got:?}", self.method)))
    }

    pub(crate) fn name(&mut self) -> Result<String> {
        match self.positional.next() {
            Some(Value::Str(s)) => Ok(s.clone()),
            _ => Err(ScriptError(format!("{}: the first value must be a name in quotes", self.method))),
        }
    }

    /// Whether a setting that was asked for had a value.
    pub(crate) fn was_given(&self, name: &str) -> bool {
        self.given.contains(&name)
    }

    pub(crate) fn get(&mut self, name: &'static str) -> Option<&'a Value> {
        self.asked.push(name);
        let i = self.named.iter().position(|(n, _)| *n == name)?;
        self.given.push(name);
        Some(self.named.remove(i).1)
    }

    pub(crate) fn text(&mut self, name: &'static str) -> Result<Option<&'a str>> {
        match self.get(name) {
            None => Ok(None),
            Some(Value::Str(s)) => Ok(Some(s)),
            Some(v) => self.fail(name, "text", v),
        }
    }

    pub(crate) fn number(&mut self, name: &'static str, default: f32) -> Result<f32> {
        match self.get(name) {
            None => Ok(default),
            Some(Value::Num(n)) if (*n as f32).is_finite() => Ok(*n as f32),
            Some(v) => self.fail(name, "a number", v),
        }
    }

    /// A number without a default.
    pub(crate) fn optional(&mut self, name: &'static str) -> Result<Option<f32>> {
        match self.get(name) {
            None => Ok(None),
            Some(Value::Num(n)) if (*n as f32).is_finite() => Ok(Some(*n as f32)),
            Some(v) => self.fail(name, "a number", v),
        }
    }

    pub(crate) fn flag(&mut self, name: &'static str, default: bool) -> Result<bool> {
        match self.get(name) {
            None => Ok(default),
            Some(Value::Num(n)) if *n == 0.0 || *n == 1.0 => Ok(*n == 1.0),
            Some(v) => self.fail(name, "true or false", v),
        }
    }

    pub(crate) fn id(&mut self, name: &'static str) -> Result<Option<u64>> {
        match self.get(name) {
            None => Ok(None),
            Some(Value::Num(n)) if is_id(*n) => Ok(Some(*n as u64)),
            Some(v) => self.fail(name, "the id of an earlier item", v),
        }
    }

    pub(crate) fn count(&mut self, name: &'static str, default: u32) -> Result<u32> {
        match self.get(name) {
            None => Ok(default),
            Some(Value::Num(n)) if n.fract() == 0.0 && (0.0..=u32::MAX as f64).contains(n) => Ok(*n as u32),
            Some(v) => self.fail(name, "a whole number", v),
        }
    }

    pub(crate) fn vector<const N: usize>(&mut self, name: &'static str) -> Result<Option<[f32; N]>> {
        let Some(v) = self.get(name) else { return Ok(None) };
        self.as_vector(name, v).map(Some)
    }

    pub(crate) fn as_vector<const N: usize>(&self, name: &str, v: &Value) -> Result<[f32; N]> {
        let mut out = [0.0; N];
        if let Value::List(items) = v {
            if items.len() == N {
                for (o, i) in out.iter_mut().zip(items) {
                    match i {
                        Value::Num(n) if (*n as f32).is_finite() => *o = *n as f32,
                        _ => return self.fail(name, &format!("a list of {N} numbers"), v),
                    }
                }
                return Ok(out);
            }
        }
        self.fail(name, &format!("a list of {N} numbers"), v)
    }

    /// `[r, g, b]` or a colour name.
    pub(crate) fn color(&mut self, name: &'static str, default: [f32; 3]) -> Result<[f32; 3]> {
        match self.get(name) {
            None => Ok(default),
            Some(Value::Str(s)) => crate::content::color(s).map(|c| [c.r, c.g, c.b]),
            Some(v) => self.as_vector(name, v),
        }
    }

    pub(crate) fn finish(mut self) -> Result<()> {
        if let Some((name, _)) = self.named.first() {
            let hint = suggest(name, self.asked.iter().copied());
            return Err(ScriptError(format!("{}: unknown setting '{name}'{hint}", self.method)));
        }
        match self.positional.next() {
            Some(v) => Err(ScriptError(format!("{}: one value too many: {v:?}", self.method))),
            None => Ok(()),
        }
    }
}

/// Whole numbers that f64 holds exactly.
fn is_id(n: f64) -> bool {
    n.fract() == 0.0 && (0.0..9_007_199_254_740_992.0).contains(&n)
}

impl StageDef {
    /// True when nothing was placed in the scene.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

/// Builds a stage from calls. Ids are indexed: scenes can hold many nodes.
#[derive(Default)]
pub(crate) struct Builder {
    pub stage: StageDef,
    /// Timeline blocks that are open while their lines run.
    pub open: Vec<Open>,
    pub rigging: rigging::State,
    nodes: HashMap<u64, NodeType>,
    meshes: HashSet<u64>,
    materials: HashSet<u64>,
    last_node: u64,
    last_asset: u64,
}

impl Builder {
    pub(crate) fn call(&mut self, method: &str, args: &[Value]) -> Result<Value> {
        if rigging::METHODS.contains(&method) {
            return rigging::call(self, method, args);
        }
        let mut a = Args::new(method, args)?;
        let made = match method {
            "picture" => {
                let d = StagePicture::default();
                self.stage.picture = Some(StagePicture {
                    width: a.count("width", d.width)?,
                    height: a.count("height", d.height)?,
                    fps: a.count("fps", d.fps)?,
                    frames: a.count("frames", d.frames)?,
                });
                None
            }
            "backdrop" => {
                self.stage.backdrop = Some(backdrop(&mut a)?);
                None
            }
            "world_light" => {
                self.stage.world_light = Some(world_light(&mut a)?);
                None
            }
            "effect" => {
                let e = self.effect(&mut a)?;
                self.stage.timeline.effects.push(e);
                None
            }
            "render_camera" => {
                match a.positional.next() {
                    Some(Value::Num(n)) if is_id(*n) => self.stage.render_camera = Some(*n as u64),
                    _ => return Err(ScriptError("render_camera(id of a camera)".into())),
                }
                None
            }
            "mesh" => {
                let name = a.name()?;
                let id = self.asset_id(&mut a)?;
                let shape = shape(&mut a)?.ok_or_else(|| {
                    ScriptError("mesh: shape = \"cube\", \"sphere\", \"plane\" or \"stored\" is missing".into())
                })?;
                if shape == StageShape::Capsules {
                    self.stage.capsules.insert(id, rigging::capsules(&mut a)?);
                }
                self.add_mesh(StageMesh { id, name, shape });
                Some(id)
            }
            "material" => {
                let name = a.name()?;
                let id = self.asset_id(&mut a)?;
                let m = surface(id, name, &mut a)?;
                self.add_material(m);
                Some(id)
            }
            _ => Some(self.node(method, &mut a)?),
        };
        a.finish()?;
        Ok(made.map_or(Value::None, |id| Value::Num(id as f64)))
    }

    pub(crate) fn node_type(&self, id: f64) -> Option<NodeType> {
        self.nodes.get(&(id as u64)).copied().filter(|_| is_id(id))
    }

    pub(crate) fn has_material(&self, id: f64) -> bool {
        is_id(id) && self.materials.contains(&(id as u64))
    }

    /// `particles = "preset"`, `debris = count` or `cape = [width, height]`.
    pub(crate) fn effect(&self, a: &mut Args) -> Result<Effect> {
        let name = a.name()?;
        let (particles, debris, cape) = (a.text("particles")?, a.get("debris"), a.vector::<2>("cape")?);
        let kind = match (particles, debris, cape) {
            (Some(p), None, None) => {
                crate::content::emitter(p)?;
                EffectKind::Particles { preset: p.into() }
            }
            (None, Some(Value::Num(n)), None) => EffectKind::Debris {
                count: *n as u32,
                power: a.number("power", 3.0)?,
                gravity: a.number("gravity", 9.8)?,
                color: a.color("color", COLOR)?,
            },
            (None, None, Some(size)) => EffectKind::Cape {
                size,
                grid: a.vector::<2>("grid")?.unwrap_or([9.0, 11.0]).map(|v| v as u32),
                wind: a.vector("wind")?.unwrap_or([0.0; 3]),
                color: a.color("color", COLOR)?,
                hides: a.id("hides")?,
            },
            _ => return Err(ScriptError("effect: give one of particles = \"...\", debris = 20, cape = [1, 2]".into())),
        };
        let e = Effect {
            name,
            start: a.number("start", 0.0)?,
            seconds: a.number("for", 1.0)?,
            seed: a.id("seed")?.unwrap_or(1),
            at: a.vector("at")?.unwrap_or([0.0; 3]),
            follow: a.id("of")?,
            kind,
        };
        let hides = if let EffectKind::Cape { hides, .. } = e.kind { hides } else { None };
        if let Some(id) = [e.follow, hides].into_iter().flatten().find(|id| !self.nodes.contains_key(id)) {
            return Err(ScriptError(format!("effect: node {id} must be made before")));
        }
        killer_core::timeline::check_effect(&e).map_err(|m| ScriptError(format!("effect: {m}")))?;
        Ok(e)
    }

    /// A node with a new id.
    pub(crate) fn add_node(&mut self, name: &str, parent: Option<u64>, p: &Place, kind: StageKind) -> u64 {
        let (id, name) = (self.last_node + 1, name.to_string());
        self.last_node = id;
        self.nodes.insert(id, node_type(&kind));
        let (position, rotation, scale) = (p.at, p.turn, p.scale);
        self.stage.nodes.push(StageNode { id, name, parent, position, rotation, scale, visible: true, kind });
        id
    }

    pub(crate) fn next_asset(&self) -> u64 {
        self.last_asset + 1
    }

    pub(crate) fn add_mesh(&mut self, m: StageMesh) {
        self.meshes.insert(m.id);
        self.last_asset = self.last_asset.max(m.id);
        self.stage.meshes.push(m);
    }

    fn add_material(&mut self, m: StageMaterial) {
        self.materials.insert(m.id);
        self.last_asset = self.last_asset.max(m.id);
        self.stage.materials.push(m);
    }

    fn asset_id(&self, a: &mut Args) -> Result<u64> {
        match a.id("id")? {
            Some(id) if self.meshes.contains(&id) || self.materials.contains(&id) => {
                Err(ScriptError(format!("{}: id {id} is used twice", a.method)))
            }
            Some(id) => Ok(id),
            None => Ok(self.last_asset + 1),
        }
    }

    fn node(&mut self, method: &str, a: &mut Args) -> Result<u64> {
        let name = a.name()?;
        let id = match a.id("id")? {
            Some(id) if self.nodes.contains_key(&id) => {
                return Err(ScriptError(format!("{method}: id {id} is used twice")))
            }
            Some(id) => id,
            None => self.last_node + 1,
        };
        let parent = a.id("parent")?;
        if let Some(p) = parent {
            if !self.nodes.contains_key(&p) {
                return Err(ScriptError(format!("{method}: parent {p} must be made before its child")));
            }
        }
        let position = a.vector("at")?.unwrap_or([0.0; 3]);
        let rotation = rotation(a, position)?;
        let scale = match a.get("scale") {
            None => [1.0; 3],
            Some(Value::Num(n)) if (*n as f32).is_finite() => [*n as f32; 3],
            Some(v) => a.as_vector("scale", v)?,
        };
        let visible = a.flag("visible", true)?;
        let kind = match method {
            "group" => StageKind::Group,
            "object" => self.object(&name, a)?,
            "light" => {
                let d = StageLight::default();
                let point = match a.text("kind")? {
                    None | Some("sun") => false,
                    Some("point") => true,
                    Some(k) => return Err(ScriptError(format!("light: kind is \"sun\" or \"point\", got {k:?}"))),
                };
                StageKind::Light(StageLight {
                    point,
                    color: a.color("color", d.color)?,
                    intensity: a.number("intensity", d.intensity)?,
                    radius: a.number("radius", d.radius)?,
                    specular: a.flag("specular", d.specular)?,
                    shadow: a.flag("shadow", d.shadow)?,
                })
            }
            _ => StageKind::Camera { fov: a.number("fov", CAMERA.0)?, near: a.number("near", CAMERA.1)? },
        };
        self.nodes.insert(id, node_type(&kind));
        self.last_node = self.last_node.max(id);
        self.stage.nodes.push(StageNode { id, name, parent, position, rotation, scale, visible, kind });
        Ok(id)
    }

    /// `mesh =` and `material =` name earlier items; without them the shape and
    /// the surface are given in place.
    fn object(&mut self, name: &str, a: &mut Args) -> Result<StageKind> {
        let mesh = match a.id("mesh")? {
            Some(id) if self.meshes.contains(&id) => id,
            Some(id) => return Err(ScriptError(format!("object: mesh {id} does not exist"))),
            None => {
                let shape = shape(a)?
                    .filter(|s| *s != StageShape::Capsules)
                    .ok_or_else(|| ScriptError("object: give mesh = ... or shape = \"cube\"".into()))?;
                let id = self.last_asset + 1;
                self.add_mesh(StageMesh { id, name: name.into(), shape });
                id
            }
        };
        let material = self.material_of(name, "object", a)?;
        Ok(StageKind::Object { mesh, material })
    }

    /// The material named by `material =`, or a new one from the surface settings.
    pub(crate) fn material_of(&mut self, name: &str, word: &str, a: &mut Args) -> Result<u64> {
        match a.id("material")? {
            Some(id) if self.materials.contains(&id) => Ok(id),
            Some(id) => Err(ScriptError(format!("{word}: material {id} does not exist"))),
            None => {
                let id = self.last_asset + 1;
                let m = surface(id, name.into(), a)?;
                self.add_material(m);
                Ok(id)
            }
        }
    }
}

fn node_type(kind: &StageKind) -> NodeType {
    match kind {
        StageKind::Group => NodeType::Group,
        StageKind::Object { .. } => NodeType::Object,
        StageKind::Light(_) => NodeType::Light,
        StageKind::Camera { .. } => NodeType::Camera,
    }
}

pub(crate) fn backdrop(a: &mut Args) -> Result<StageBackdrop> {
    let kind = a.name()?;
    let (radial, names) = match kind.as_str() {
        "vertical" => (false, ("top", "bottom")),
        "radial" => (true, ("center", "edge")),
        _ => return Err(ScriptError(format!("backdrop: \"vertical\" or \"radial\", got {kind:?}"))),
    };
    Ok(StageBackdrop { radial, from: a.color(names.0, COLOR)?, to: a.color(names.1, COLOR)? })
}

pub(crate) fn world_light(a: &mut Args) -> Result<StageWorldLight> {
    let d = WORLD_LIGHT;
    Ok(StageWorldLight {
        ambient: a.number("ambient", d.ambient)?,
        top: a.color("top", d.top)?,
        horizon: a.color("horizon", d.horizon)?,
        bottom: a.color("bottom", d.bottom)?,
        intensity: a.number("intensity", d.intensity)?,
    })
}

fn shape(a: &mut Args) -> Result<Option<StageShape>> {
    Ok(Some(match a.text("shape")? {
        None => return Ok(None),
        Some("stored") => StageShape::Stored,
        Some("capsules") => StageShape::Capsules,
        Some("cube") => StageShape::Cube { size: a.number("size", 1.0)? },
        Some("sphere") => StageShape::Sphere {
            radius: a.number("size", 0.5)?,
            segments: a.count("segments", 48)?,
            rings: a.count("rings", 24)?,
        },
        Some("plane") => StageShape::Plane { size: a.number("size", 10.0)?, subdivisions: a.count("subdivisions", 1)? },
        Some(s) => {
            let hint = suggest(s, ["cube", "sphere", "plane", "capsules", "stored"].into_iter());
            return Err(ScriptError(format!("{}: unknown shape {s:?}{hint}", a.method)));
        }
    }))
}

fn surface(id: u64, name: String, a: &mut Args) -> Result<StageMaterial> {
    let (color, emissive) = (a.color("color", COLOR)?, a.color("emissive", [0.0; 3])?);
    let mut surface = [0.0; 11];
    for (v, (key, default)) in surface.iter_mut().zip(SURFACE) {
        *v = a.number(key, default)?;
    }
    Ok(StageMaterial { id, name, color, emissive, surface })
}

/// `turn` (quaternion), `rotate` (degrees; Y, then X, then Z) or `look_at`.
pub(crate) fn rotation(a: &mut Args, position: [f32; 3]) -> Result<[f32; 4]> {
    let (turn, rotate, look) = (a.vector::<4>("turn")?, a.vector::<3>("rotate")?, a.vector::<3>("look_at")?);
    let (x, y) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
    let q = match (turn, rotate, look) {
        (None, None, None) => return Ok([0.0, 0.0, 0.0, 1.0]),
        (Some(q), None, None) => return Ok(q),
        (None, Some(d), None) => return Ok(turned(d)),
        (None, None, Some(t)) => {
            let f = Vec3::new(t[0] - position[0], t[1] - position[1], t[2] - position[2]);
            if f.length() < 1e-6 {
                return Err(ScriptError(format!("{}: look_at is the node's own place", a.method)));
            }
            let f = f.normalize();
            Quat::from_axis_angle(y, (-f.x).atan2(-f.z)) * Quat::from_axis_angle(x, f.y.clamp(-1.0, 1.0).asin())
        }
        _ => return Err(ScriptError(format!("{}: use only one of turn, rotate and look_at", a.method))),
    };
    let q = q.normalize();
    Ok([q.x, q.y, q.z, q.w])
}

/// Quaternion of angles in degrees; Y, then X, then Z.
pub(crate) fn turned(d: [f32; 3]) -> [f32; 4] {
    let q = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), d[1].to_radians())
        * Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), d[0].to_radians())
        * Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), d[2].to_radians());
    let q = q.normalize();
    [q.x, q.y, q.z, q.w]
}

// ------------------------------------------------------------ stage -> Killer

impl StageDef {
    /// Killer text that runs to an equal stage. The same stage always gives the
    /// same text. Settings at their default are left out.
    pub fn to_killer(&self) -> String {
        let mut o = String::from("let studio = Studio()\n");
        if let Some(t) = &self.title {
            let _ = writeln!(o, "studio.title({})", quoted(t));
        }
        if let Some(p) = &self.picture {
            let _ = writeln!(
                o,
                "studio.picture(width = {}, height = {}, fps = {}, frames = {})",
                p.width, p.height, p.fps, p.frames
            );
        }
        if let Some(b) = &self.backdrop {
            let _ = writeln!(o, "studio.backdrop({})", backdrop_text(b));
        }
        if let Some(w) = &self.world_light {
            let _ = writeln!(o, "studio.world_light({})", world_light_text(w));
        }
        section(&mut o, "Materials", self.materials.is_empty());
        for m in &self.materials {
            let mut c = Line::new("material", &m.name, m.id);
            c.list("color", &m.color, &COLOR);
            c.list("emissive", &m.emissive, &[0.0; 3]);
            for (v, (key, default)) in m.surface.iter().zip(SURFACE) {
                c.number(key, *v, default);
            }
            c.end(&mut o, 0);
        }
        section(
            &mut o,
            "Meshes (\"stored\" ones keep their triangles in the binary part of the project file)",
            self.meshes.is_empty(),
        );
        for m in &self.meshes {
            let mut c = Line::new("mesh", &m.name, m.id);
            match m.shape {
                StageShape::Stored => c.set("shape", "\"stored\""),
                StageShape::Capsules => {
                    c.set("shape", "\"capsules\"");
                    if let Some(s) = self.capsules.get(&m.id) {
                        c.set("segments", &s.segments.to_string());
                        c.set("parts", &rigging::capsules_text(s));
                    }
                }
                StageShape::Cube { size } => {
                    c.set("shape", "\"cube\"");
                    c.set("size", &number(size));
                }
                StageShape::Sphere { radius, segments, rings } => {
                    c.set("shape", "\"sphere\"");
                    c.set("size", &number(radius));
                    c.set("segments", &segments.to_string());
                    c.set("rings", &rings.to_string());
                }
                StageShape::Plane { size, subdivisions } => {
                    c.set("shape", "\"plane\"");
                    c.set("size", &number(size));
                    c.set("subdivisions", &subdivisions.to_string());
                }
            }
            c.end(&mut o, 0);
        }
        section(&mut o, "Scene", self.nodes.is_empty());
        let mut depth: HashMap<u64, usize> = HashMap::new();
        for n in &self.nodes {
            let level = n.parent.and_then(|p| depth.get(&p)).map_or(0, |d| d + 1);
            depth.insert(n.id, level);
            let method = match n.kind {
                StageKind::Group => "group",
                StageKind::Object { .. } => "object",
                StageKind::Light(_) => "light",
                StageKind::Camera { .. } => "stage_camera",
            };
            let mut c = Line::new(method, &n.name, n.id);
            if let Some(p) = n.parent {
                c.set("parent", &p.to_string());
            }
            match n.kind {
                StageKind::Group => {}
                StageKind::Object { mesh, material } => {
                    c.set("mesh", &mesh.to_string());
                    c.set("material", &material.to_string());
                }
                StageKind::Light(l) => {
                    let d = StageLight::default();
                    if l.point {
                        c.set("kind", "\"point\"");
                    }
                    c.list("color", &l.color, &d.color);
                    c.number("intensity", l.intensity, d.intensity);
                    c.number("radius", l.radius, d.radius);
                    c.flag("specular", l.specular, d.specular);
                    c.flag("shadow", l.shadow, d.shadow);
                }
                StageKind::Camera { fov, near } => {
                    c.number("fov", fov, CAMERA.0);
                    c.number("near", near, CAMERA.1);
                }
            }
            c.list("at", &n.position, &[0.0; 3]);
            c.list("turn", &n.rotation, &[0.0, 0.0, 0.0, 1.0]);
            c.list("scale", &n.scale, &[1.0; 3]);
            c.flag("visible", n.visible, true);
            // Deep trees stay readable (and small) with a bounded indent.
            c.end(&mut o, level.min(12));
        }
        if let Some(id) = self.render_camera {
            let _ = writeln!(o, "\nstudio.render_camera({id})");
        }
        section(&mut o, "Effects", self.timeline.effects.is_empty());
        for e in &self.timeline.effects {
            effect_line("studio.effect(", e).end(&mut o, 0);
        }
        rigging::write(&mut o, &self.rigs);
        crate::timeline::write(&mut o, &self.timeline);
        crate::audio::write(&mut o, &self.timeline.audio);
        o
    }
}

/// The effect without a closing bracket, after `start`.
fn effect_line(start: &str, e: &Effect) -> Line {
    let mut c = Line(format!("{start}{}", quoted(&e.name)));
    match &e.kind {
        EffectKind::Particles { preset } => c.set("particles", &quoted(preset)),
        EffectKind::Debris { count, power, gravity, color } => {
            c.set("debris", &count.to_string());
            c.set("power", &number(*power));
            c.set("gravity", &number(*gravity));
            c.set("color", &list(color));
        }
        EffectKind::Cape { size, grid, wind, color, hides } => {
            c.set("cape", &list(size));
            c.set("grid", &format!("[{}, {}]", grid[0], grid[1]));
            c.set("wind", &list(wind));
            c.set("color", &list(color));
            if let Some(h) = hides {
                c.set("hides", &h.to_string());
            }
        }
    }
    if let Some(f) = e.follow {
        c.set("of", &f.to_string());
    }
    c.list("at", &e.at, &[0.0; 3]);
    c.set("seed", &e.seed.to_string());
    c.set("start", &number(e.start));
    c.set("for", &number(e.seconds));
    c
}

/// The line of an effect inside a shot.
pub(crate) fn shot_effect_text(e: &Effect) -> String {
    effect_line("effect ", e).0
}

pub(crate) fn backdrop_text(b: &StageBackdrop) -> String {
    let (kind, from, to) = if b.radial { ("radial", "center", "edge") } else { ("vertical", "top", "bottom") };
    format!("{kind:?}, {from} = {}, {to} = {}", list(&b.from), list(&b.to))
}

pub(crate) fn world_light_text(w: &StageWorldLight) -> String {
    format!(
        "ambient = {}, top = {}, horizon = {}, bottom = {}, intensity = {}",
        number(w.ambient),
        list(&w.top),
        list(&w.horizon),
        list(&w.bottom),
        number(w.intensity)
    )
}

pub(crate) fn section(o: &mut String, title: &str, empty: bool) {
    if !empty {
        let _ = writeln!(o, "\n// {title}");
    }
}

/// One `studio.method("name", id = ..., ...)` line.
struct Line(String);

impl Line {
    fn new(method: &str, name: &str, id: u64) -> Line {
        Line(format!("studio.{method}({}, id = {id}", quoted(name)))
    }
    fn set(&mut self, key: &str, value: &str) {
        let _ = write!(self.0, ", {key} = {value}");
    }
    fn number(&mut self, key: &str, v: f32, default: f32) {
        if v.to_bits() != default.to_bits() {
            self.set(key, &number(v));
        }
    }
    fn flag(&mut self, key: &str, v: bool, default: bool) {
        if v != default {
            self.set(key, if v { "true" } else { "false" });
        }
    }
    fn list(&mut self, key: &str, v: &[f32], default: &[f32]) {
        if v.iter().zip(default).any(|(a, b)| a.to_bits() != b.to_bits()) {
            self.set(key, &list(v));
        }
    }
    fn end(self, o: &mut String, level: usize) {
        let _ = writeln!(o, "{}{})", "  ".repeat(level), self.0);
    }
}

pub(crate) fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '"' | '\\' => o.extend(['\\', c]),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub(crate) fn list(v: &[f32]) -> String {
    format!("[{}]", v.iter().map(|x| number(*x)).collect::<Vec<_>>().join(", "))
}

/// Shortest text that reads back to the same bits.
pub(crate) fn number(v: f32) -> String {
    let short = v.to_string();
    // Killer reads numbers as f64, so rounding happens twice; in the rare case
    // where that matters, write the exact value.
    match short.parse::<f64>() {
        Ok(back) if (back as f32).to_bits() == v.to_bits() => short,
        _ => (v as f64).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run_killer_stage;

    const DEMO: &str = r#"
        let studio = Studio()
        studio.title("Demo")
        studio.picture(width = 640, height = 360)
        studio.backdrop("radial", center = "red", edge = [0.1, 0, 0.2])
        let paint = studio.material("Paint", color = [0.86, 0.38, 0.16], roughness = 0.35)
        let ball = studio.mesh("Ball", shape = "sphere", size = 0.4, segments = 16, rings = 8)
        let ring = studio.group("Ring \"A\"\n", at = [0, 1, -0.5], rotate = [0, 90, 0])
        for i in range(6) {
            studio.object("Ball " + i, parent = ring, mesh = ball, material = paint, at = [i * 0.5, 0, 0])
        }
        studio.object("Box", shape = "cube", color = "green", scale = 2, visible = false)
        studio.light("Lamp", kind = "point", at = [0, 4, 0], shadow = false)
        let cam = studio.stage_camera("Cam", at = [0, 1, 5], look_at = [0, 1, 0], fov = 40)
        studio.render_camera(cam)
    "#;

    #[test]
    fn a_scene_in_killer_becomes_a_stage() {
        let s = run_killer_stage(DEMO).unwrap();
        assert_eq!((s.materials.len(), s.meshes.len(), s.nodes.len()), (2, 2, 10));
        assert_eq!(s.picture, Some(StagePicture { width: 640, height: 360, fps: 30, frames: 300 }));
        let last = &s.nodes[6];
        assert_eq!((last.name.as_str(), last.parent, last.position), ("Ball 5", Some(1), [2.5, 0.0, 0.0]));
        // Turned 90 degrees around Y.
        let h = std::f32::consts::FRAC_1_SQRT_2;
        assert!(s.nodes[0].rotation.iter().zip([0.0, h, 0.0, h]).all(|(a, b)| (a - b).abs() < 1e-6));
        assert_eq!(s.nodes[7].scale, [2.0; 3]);
        assert!(!s.nodes[7].visible);
        assert_eq!(s.render_camera, Some(10));
    }

    #[test]
    fn look_at_turns_minus_z_to_the_target() {
        for t in [[3.0, -2.0, 1.0], [0.0, 5.0, 0.1], [-1.0, 0.0, 4.0]] {
            let src = format!("studio.stage_camera(\"c\", look_at = [{}, {}, {}])", t[0], t[1], t[2]);
            let q = run_killer_stage(&src).unwrap().nodes[0].rotation;
            let f = Quat { x: q[0], y: q[1], z: q[2], w: q[3] }.rotate(Vec3::new(0.0, 0.0, -1.0));
            let want = Vec3::new(t[0], t[1], t[2]).normalize();
            assert!((f - want).length() < 1e-5);
        }
    }

    #[test]
    fn written_text_runs_to_the_same_stage() {
        let mut s = run_killer_stage(DEMO).unwrap();
        // Awkward numbers, names and flags.
        s.nodes[0].position = [-0.0, 1.0e-38, 16_777_217.0];
        s.nodes[1].rotation = [0.1, -0.2, 1.0 / 3.0, f32::MIN_POSITIVE];
        s.nodes[2].name = "tab\there # not a comment // \\ \r".into();
        s.world_light = Some(StageWorldLight { ambient: f32::MAX, ..WORLD_LIGHT });
        let text = s.to_killer();
        let back = run_killer_stage(&text).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.nodes[0].position[0].to_bits(), (-0.0f32).to_bits());
        assert_eq!(back.to_killer(), text);
    }

    #[test]
    fn numbers_keep_their_bits() {
        let mut x = 0x9E37_79B9u32;
        for _ in 0..200_000 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let v = f32::from_bits(x);
            if v.is_finite() {
                assert_eq!((number(v).parse::<f64>().unwrap() as f32).to_bits(), x);
            }
        }
    }

    #[test]
    fn mistakes_are_explained() {
        let e = |src: &str| run_killer_stage(src).unwrap_err().0;
        assert_eq!(
            e("studio.light(\"a\", intensty = 2)"),
            "line 1: light: unknown setting 'intensty', did you mean 'intensity'?"
        );
        assert_eq!(e("\nstudio.group(\"a\", parent = 4)"), "line 2: group: parent 4 must be made before its child");
        assert!(e("studio.object(\"a\", shape = \"cub\")").contains("did you mean 'cube'?"));
        assert!(e("studio.object(\"a\", shape = \"cube\", at = [1, 2])").contains("a list of 3 numbers"));
        assert!(e("studio.group(\"a\", id = 1)\nstudio.group(\"b\", id = 1)").contains("used twice"));
        assert!(e("studio.group(\"a\", at = [0,0,0], at = [0,0,0])").contains("given twice"));
        assert!(e("studio.group()").contains("name in quotes"));
        assert!(e("studio.object(\"a\", mesh = 7)").contains("mesh 7 does not exist"));
        assert!(e("include(\"x.killer\")").contains("include is not allowed"));
        assert!(e("studio.gruop(\"x\")").contains("did you mean 'group'?"));
    }

    #[test]
    fn a_movie_script_can_dress_its_set() {
        let plan = crate::run_killer_script(
            "let studio = Studio()
             let hero = studio.character(\"H\")
             studio.play(hero, \"idle\", 1)
             studio.light(\"Extra\", kind = \"point\", at = [0, 3, 0])",
        )
        .unwrap();
        assert_eq!((plan.segments.len(), plan.stage.nodes.len()), (1, 1));
        // A stage alone is a complete script; an empty one still is not.
        assert!(crate::run_killer_script("studio.group(\"g\")").is_ok());
        assert!(crate::run_killer_script("let a = 1").is_err());
    }
}
