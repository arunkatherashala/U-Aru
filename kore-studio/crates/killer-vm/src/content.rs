//! Built-in content: sets, character bodies, clips, effects and film defaults.
//!
//! All of it is Killer text in the `killer` folder, read at run time: from the
//! folder named by `KORE_STUDIO_KILLER`, a `killer` folder next to the program
//! or the source folder. A copy inside the program is used where a file is
//! missing. Files are read once per run of the program.
//!
//! These files calculate with 32-bit numbers, as the engine does, so that a
//! formula gives the same bits here as in Rust.

use crate::{interpret, parts, PlanBuilder, Result, ScriptError, Value};
use killer_core::animation::Clip;
use killer_core::framework::CharacterConfig;
use killer_core::math::Vec3;
use killer_core::rig::Rig;
use killer_core::scene::{Color, Material, Node, Scene};
use killer_core::vfx::{build_vfx_node, Emitter};
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

macro_rules! embedded {
    ($($name:literal)*) => {
        &[$(($name, include_str!(concat!("../../../killer/", $name)))),*]
    };
}

const EMBEDDED: &[(&str, &str)] = embedded![
    "animations/gait.killer"
    "animations/library.killer"
    "animations/standard.killer"
    "bodies/body_apple.killer"
    "bodies/body_dragon.killer"
    "bodies/crown.killer"
    "bodies/crown_gold.killer"
    "bodies/crown_horned.killer"
    "bodies/crown_none.killer"
    "bodies/hero.killer"
    "bodies/rig.killer"
    "bodies/watermelon.killer"
    "bodies/weapon_none.killer"
    "bodies/weapon_solar_blade.killer"
    "bodies/weapon_void_staff.killer"
    "libs/colors.killer"
    "libs/materials.killer"
    "sets/apple_king.killer"
    "sets/dark_castle.killer"
    "sets/dark_king.killer"
    "sets/green.killer"
    "sets/magic_forest.killer"
    "sets/purple.killer"
    "sets/red.killer"
    "sets/team.killer"
    "sets/yellow.killer"
    "studio/backdrop.killer"
    "studio/effects.killer"
    "studio/film.killer"
    "studio/starter.killer"
];

/// The folder the files are read from, if there is one.
pub fn folder() -> Option<&'static PathBuf> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let named = std::env::var_os("KORE_STUDIO_KILLER").map(PathBuf::from);
            let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("killer")));
            let source = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../killer"));
            [named, beside, Some(source)].into_iter().flatten().find(|d| d.join("studio").is_dir())
        })
        .as_ref()
}

/// Text of a content file, by its path below the `killer` folder.
pub fn text(name: &str) -> Result<String> {
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || "_-/.".contains(c)) && !name.contains("..");
    if plain && !name.starts_with('/') {
        if let Some(path) = folder().map(|f| f.join(name)).filter(|p| p.is_file()) {
            return std::fs::read_to_string(&path).map_err(|e| ScriptError(format!("{}: {e}", path.display())));
        }
        if let Some((_, text)) = EMBEDDED.iter().find(|(n, _)| *n == name) {
            return Ok(text.to_string());
        }
    }
    Err(ScriptError(format!("there is no content file {name}")))
}

/// Names of the files `dir/prefix*.killer`, without prefix and ending.
pub fn names(dir: &str, prefix: &str) -> Vec<String> {
    let mut files: Vec<String> =
        EMBEDDED.iter().filter_map(|(n, _)| n.strip_prefix(dir)?.strip_prefix('/')).map(String::from).collect();
    let listed = folder().and_then(|f| std::fs::read_dir(f.join(dir)).ok());
    files.extend(listed.into_iter().flatten().filter_map(|e| e.ok()?.file_name().into_string().ok()));
    let mut out: Vec<String> =
        files.iter().filter_map(|f| f.strip_prefix(prefix)?.strip_suffix(".killer")).map(String::from).collect();
    out.sort();
    out.dedup();
    out
}

fn run(file: &str, vars: Vec<(&str, Value)>) -> Result<PlanBuilder> {
    let vars = vars.into_iter().map(|(n, v)| (n.to_string(), v)).collect();
    interpret(&text(file)?, file, None, true, vars)
}

type Clips = HashMap<String, Clip>;

fn clips(file: &str, store: &'static OnceLock<Result<Clips>>) -> Result<&'static Clips> {
    let load = || {
        let mut heroes = run(file, Vec::new())?.plan.characters;
        heroes.pop().map(|c| c.clips).ok_or_else(|| ScriptError(format!("{file}: no studio.character(...)")))
    };
    store.get_or_init(load).as_ref().map_err(Clone::clone)
}

fn library() -> Result<&'static Clips> {
    static STORE: OnceLock<Result<Clips>> = OnceLock::new();
    clips("animations/library.killer", &STORE)
}

/// Clips every character can play.
pub fn clip_library() -> Vec<Clip> {
    library().map(|c| c.values().cloned().collect()).unwrap_or_default()
}

pub fn find_clip(name: &str) -> Option<Clip> {
    library().ok()?.get(&name.to_lowercase().replace([' ', '-'], "_")).cloned()
}

/// Clips of characters made with `hero.build()`.
pub fn standard_clips() -> Result<&'static Clips> {
    static STORE: OnceLock<Result<Clips>> = OnceLock::new();
    clips("animations/standard.killer", &STORE)
}

/// Loads what every movie script may need, so that a mistake in those files is
/// reported where the script starts.
pub(crate) fn check() -> Result<()> {
    colors()?;
    surfaces()?;
    library()?;
    presets().map(drop)
}

/// Runs `load`, unless this thread is already in it: a file that needs itself
/// is a mistake in the file.
fn once<T>(
    file: &str,
    busy: &'static std::thread::LocalKey<Cell<bool>>,
    store: &'static OnceLock<Result<T>>,
    load: impl FnOnce() -> Result<T>,
) -> Result<&'static T> {
    if busy.get() {
        return Err(ScriptError(format!("{file} uses names that it defines itself")));
    }
    let load = || {
        busy.set(true);
        let loaded = load();
        busy.set(false);
        loaded
    };
    store.get_or_init(load).as_ref().map_err(Clone::clone)
}

fn colors() -> Result<&'static HashMap<String, Color>> {
    static STORE: OnceLock<Result<HashMap<String, Color>>> = OnceLock::new();
    thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
    const FILE: &str = "libs/colors.killer";
    once(FILE, &BUSY, &STORE, || unique(FILE, run(FILE, Vec::new())?.colors))
}

fn surfaces() -> Result<&'static HashMap<String, Material>> {
    static STORE: OnceLock<Result<HashMap<String, Material>>> = OnceLock::new();
    thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
    const FILE: &str = "libs/materials.killer";
    once(FILE, &BUSY, &STORE, || unique(FILE, run(FILE, Vec::new())?.surfaces))
}

fn unique<T>(file: &str, items: Vec<(String, T)>) -> Result<HashMap<String, T>> {
    let mut out = HashMap::new();
    for (name, item) in items {
        if out.insert(name.clone(), item).is_some() {
            return Err(ScriptError(format!("{file}: {name:?} is there twice")));
        }
    }
    Ok(out)
}

/// A colour by name; unknown names have always been grey. An error means that
/// the colour file has a mistake.
pub fn color(name: &str) -> Result<Color> {
    let all = colors()?;
    Ok(*all.get(name).or_else(|| all.get("unknown")).unwrap_or(&Color::rgb(0.8, 0.8, 0.8)))
}

/// Whether the colour file has this name, and if not, which one is close.
pub(crate) fn check_color(name: &str) -> Result<()> {
    let all = colors()?;
    if all.contains_key(name) {
        return Ok(());
    }
    Err(ScriptError(format!("unknown colour {name:?}{}", crate::suggest(name, all.keys().map(String::as_str)))))
}

/// A surface in the given colour. Unknown names have always been shiny.
pub fn surface(preset: &str, color: Color) -> Result<Material> {
    Ok(surfaces()?.get(preset).map_or(Material::shiny(color), |m| Material { color, ..*m }))
}

/// Names of all surfaces, sorted.
pub fn surface_names() -> Result<Vec<&'static str>> {
    let mut names: Vec<&str> = surfaces()?.keys().map(String::as_str).collect();
    names.sort_unstable();
    Ok(names)
}

fn presets() -> Result<&'static Vec<Emitter>> {
    static STORE: OnceLock<Result<Vec<Emitter>>> = OnceLock::new();
    STORE.get_or_init(|| Ok(run("studio/effects.killer", Vec::new())?.presets)).as_ref().map_err(Clone::clone)
}

pub fn emitter(preset: &str) -> Result<&'static Emitter> {
    let all = presets()?;
    all.iter().find(|e| e.preset == preset).ok_or_else(|| {
        let known: Vec<&str> = all.iter().map(|e| e.preset.as_str()).collect();
        ScriptError(format!("unknown VFX preset '{preset}' ({})", known.join("|")))
    })
}

/// The effect `t` seconds after its start.
pub fn effect_node(preset: &str, seed: u64, t: f32, origin: Vec3) -> Result<Node> {
    Ok(build_vfx_node(emitter(preset)?, seed, t, origin))
}

/// The starting plan of a movie script, with the film defaults.
pub(crate) fn film() -> Result<crate::MoviePlan> {
    static STORE: OnceLock<Result<crate::MoviePlan>> = OnceLock::new();
    STORE.get_or_init(|| Ok(run("studio/film.killer", Vec::new())?.plan)).clone()
}

fn set(name: &str) -> Result<Arc<Scene>> {
    static STORE: Mutex<Option<HashMap<String, Result<Arc<Scene>>>>> = Mutex::new(None);
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let known = store.get_or_insert_with(HashMap::new);
    if let Some(s) = known.get(name) {
        return s.clone();
    }
    let file = format!("sets/{name}.killer");
    let scene = run(&file, Vec::new())
        .and_then(|b| b.scene.map(Arc::new).ok_or_else(|| ScriptError(format!("{file}: no Scene()"))));
    known.insert(name.into(), scene.clone());
    scene
}

/// Unknown names have always meant the forest.
fn set_name(name: &str) -> &str {
    if text(&format!("sets/{name}.killer")).is_ok() {
        name
    } else {
        "magic_forest"
    }
}

pub(crate) fn check_set(name: &str) -> Result<()> {
    set(set_name(name)).map(drop)
}

/// A named set. A file with a mistake gives an empty scene; `check_set` has
/// told the script about it.
pub fn backdrop_scene(name: &str) -> Scene {
    set(set_name(name)).map_or_else(|_| Scene::new(), |s| (*s).clone())
}

fn body(file: &str, vars: Vec<(&str, Value)>) -> Result<(Node, Rig)> {
    let c = run(file, vars)?.plan.characters.pop();
    c.map(|c| (c.node, c.rig)).ok_or_else(|| ScriptError(format!("{file}: no studio.character(...)")))
}

pub fn watermelon_superhero() -> Node {
    static STORE: OnceLock<Result<(Node, Rig)>> = OnceLock::new();
    let built = STORE.get_or_init(|| body("bodies/watermelon.killer", Vec::new()));
    built.as_ref().map_or_else(|_| Node::new("WatermelonHero"), |(n, _)| n.clone())
}

pub fn standard_rig() -> Result<Rig> {
    Ok(body("bodies/rig.killer", vec![("name", Value::Str("Hero".into()))])?.1)
}

/// Builds a whole character from its settings (`hero.config(...)`).
pub fn character(c: &CharacterConfig) -> Result<(Node, Rig)> {
    c.validate().map_err(ScriptError)?;
    for (kind, name) in [("body", &c.body), ("crown", &c.crown), ("weapon", &c.weapon)] {
        parts::check_choice(kind, name)?;
    }
    if c.body == "cluster" {
        return Err(ScriptError("cluster body is a geometry override (authored in Killer)".into()));
    }
    let text = |s: &String| Value::Str(s.clone());
    let color = parts::color_value;
    body(
        "bodies/hero.killer",
        vec![
            ("name", text(&c.name)),
            ("body", text(&c.body)),
            ("crown", text(&c.crown)),
            ("weapon", text(&c.weapon)),
            ("skin_preset", text(&c.skin_preset)),
            ("armor_preset", text(&c.armor_preset)),
            ("skin", color(c.skin)),
            ("skin_dark", color(c.skin_dark)),
            ("skin_light", color(c.skin_light)),
            ("armor", color(c.armor)),
            ("trim", color(c.trim)),
            ("cape", color(c.cape)),
            ("iris", color(c.iris)),
            ("energy", color(c.energy)),
            ("energy_core", color(c.energy_core)),
            ("scale_color", color(c.scale_color)),
            ("brow_tilt", Value::Num(c.brow_tilt.into())),
            ("body_width", Value::Num(c.body_width.into())),
        ],
    )
}
