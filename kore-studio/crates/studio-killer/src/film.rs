//! The finished picture of a moment: poses from the timeline plus simulated
//! effects. The viewport, the film renderer and the tests all call
//! [`frame_at`]; it depends on nothing but the project and the time.

use killer_core::math::Vec3 as KVec3;
use killer_core::physics::{debris_node, spawn_debris, Cloth, World, FIXED_DT};
use killer_core::scene::{Color, Material as KMaterial, Mesh as KMesh, Node as KNode};
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex};
use studio_core::animation::{self, on_node, Frame};
use studio_core::glam::Vec3;
use studio_core::timeline::{number, Cut, Effect, EffectKind, Property};
use studio_core::{Command, Material, MeshAsset, MeshData, Node, NodeId, NodeKind, Project};

pub use studio_world::convert::{mesh_data, painted, placed, rgb, vec3};

/// The film at `t` seconds, with effects and the world around it.
pub fn frame_at(project: &Project, t: f32) -> Frame {
    let mut f = posed_at(project, t);
    studio_rig::bend_meshes(&mut f.first);
    if let Some((p, _)) = &mut f.second {
        studio_rig::bend_meshes(p);
    }
    crate::shutter::open(project, t, &mut f);
    f
}

/// What is seen while the shutter is open: the film at `t` first, then the
/// moments before it that are joined with it. One frame unless the film asks for
/// more (`blur_steps`).
pub fn frames_at(project: &Project, t: f32) -> Vec<Frame> {
    let now = frame_at(project, t);
    let steps = project.settings().look.blur_steps;
    let shutter = now.first.render_camera().map_or(0.0, |(_, c)| c.lens.shutter);
    if steps < 2 || shutter <= 0.0 {
        return vec![now];
    }
    let open = shutter / 360.0 / project.settings().fps as f32;
    // Never back into the shot before.
    let start = project.timeline().locate(t).map_or(0.0, |m| project.timeline().starts()[m.cut]);
    let number = now.first.shown.frame;
    let times = (1..steps).map(|i| (t - open * i as f32 / (steps - 1) as f32).max(start));
    let mut all = vec![now.clone()];
    all.extend(times.map(|t| frame_at(project, t)));
    for f in &mut all {
        for p in [Some(&mut f.first), f.second.as_mut().map(|s| &mut s.0)].into_iter().flatten() {
            // The camera moves from picture to picture already.
            p.shown.camera_before = None;
            p.shown.frame = number;
        }
    }
    all
}

/// Like [`frame_at`], but skins are still at rest: for the window, where the
/// graphics card bends them.
pub fn posed_at(project: &Project, t: f32) -> Frame {
    let mut f = animation::frame_at(project, t);
    let timeline = project.timeline();
    let moment = timeline.locate(t);
    // Rigs first (effects may follow bones), then effects of the film and of the shot, which count from its start.
    let finish = |p: &mut Project, at: Option<(usize, f32)>| {
        studio_rig::solve(p);
        add_effects(p, &timeline.effects, t);
        let shot = at.and_then(|(cut, local)| Some((timeline.shots.get(&timeline.cuts.get(cut)?.shot)?, local)));
        if let Some((shot, local)) = shot {
            add_effects(p, &shot.effects, local);
        }
        // Emitters of the film and of the shots, once, before the weather of the world is added to them.
        crate::particles::show(p, t);
        studio_world::show(p, t);
    };
    finish(&mut f.first, moment.map(|m| (m.cut, m.local)));
    if let Some((p, _)) = &mut f.second {
        finish(p, moment.and_then(|m| m.next).map(|(cut, local, _)| (cut, local)));
    }
    f
}

/// The picture that a shot asks for, and its size. A shot that the film uses
/// looks as in the film; others stand alone, without effects of the film.
pub fn still(project: &Project, name: &str) -> Option<(Vec<Frame>, (u32, u32))> {
    let t = project.timeline();
    let shot = t.shots.get(name)?;
    let p = shot.picture?;
    // The end already belongs to the next shot.
    let at = p.at.min(shot.seconds * 0.999);
    let size = (p.width, p.height);
    if let Some(cut) = t.cuts.iter().position(|c| c.shot == name) {
        return Some((frames_at(project, t.starts()[cut] + at), size));
    }
    let mut alone = project.clone();
    for c in [Command::SetEffects(Vec::new()), Command::SetCuts(vec![Cut { shot: name.into(), dissolve: 0.0 }])] {
        c.apply(&mut alone).ok()?;
    }
    Some((frames_at(&alone, at), size))
}

/// Every shot that is a picture, and a file name for it.
pub fn stills(project: &Project) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (name, _) in project.timeline().shots.iter().filter(|(_, s)| s.picture.is_some()) {
        let plain = |c: char| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c };
        let wanted: String = name.chars().map(plain).collect();
        let wanted = match wanted.trim_matches([' ', '.']) {
            "" => "picture",
            w => w,
        };
        // Windows does not tell capital letters apart.
        let taken = |n: &str| out.iter().any(|(_, f)| f.to_lowercase() == format!("{n}.png").to_lowercase());
        let file = format!("{}.png", animation::free_name(taken, wanted));
        out.push((name.clone(), file));
    }
    out
}

/// Puts the effects running at `t` into a posed copy.
fn add_effects(p: &mut Project, effects: &[Effect], t: f32) {
    for e in effects {
        let local = t - e.start;
        if matches!(e.kind, EffectKind::Emitter { .. }) {
            continue;
        }
        if !(0.0..=e.seconds).contains(&local) {
            continue;
        }
        let base = e.follow.map_or(Vec3::ZERO, |n| p.scene().world(NodeId(n)).w_axis.truncate());
        let at = KVec3::new(base.x + e.at[0], base.y + e.at[1], base.z + e.at[2]);
        if let EffectKind::Cape { hides: Some(node), .. } = e.kind {
            animation::write(p, on_node(NodeId(node), Property::Visible), number(0.0));
        }
        if let Some(node) = simulate(e, local, at) {
            show(p, e, &node);
        }
    }
}

/// A surface of `killer/libs/materials.killer` in a colour.
pub fn surface(preset: &str, name: &str, c: [f32; 3]) -> Result<Material, killer_vm::ScriptError> {
    killer_vm::content::surface(preset, killer_color(c)).map(|m| painted(name, &m))
}

/// Surface of simulated cloth, from `killer/libs/materials.killer`.
pub fn cloth_surface(color: Color) -> KMaterial {
    killer_vm::content::surface("cloth", color).unwrap_or(KMaterial::matte(color))
}

fn killer_color(c: [f32; 3]) -> Color {
    Color::rgb(c[0], c[1], c[2])
}

fn simulate(e: &Effect, local: f32, at: KVec3) -> Option<KNode> {
    match &e.kind {
        EffectKind::Emitter { .. } => None,
        // The project was loaded, so the preset exists; if not, nothing is shown.
        EffectKind::Particles { preset } => killer_vm::content::effect_node(preset, e.seed, local, at).ok(),
        EffectKind::Debris { color, .. } => match state_at(e, at, debris_steps(local)) {
            State::Debris(world) => Some(debris_node(&world.bodies, killer_color(*color))),
            State::Cape(_) => None,
        },
        EffectKind::Cape { color, .. } => match state_at(e, at, (local.max(0.0) / FIXED_DT).round() as u32) {
            State::Cape(cloth) => Some(cloth.to_node_of("Cloth", cloth_surface(killer_color(*color)))),
            State::Debris(_) => None,
        },
    }
}

/// Steps the physics world takes for this time (it counts by subtraction).
fn debris_steps(local: f32) -> u32 {
    let (mut left, mut n) = (local.max(0.0), 0);
    while left >= FIXED_DT {
        left -= FIXED_DT;
        n += 1;
    }
    n
}

/// A simulation after some number of fixed steps. The number alone decides the
/// state, so it does not matter from which earlier state it was continued.
#[derive(Clone)]
enum State {
    Debris(World),
    Cape(Cloth),
}

impl State {
    fn new(e: &Effect, at: KVec3) -> State {
        match &e.kind {
            EffectKind::Cape { size, grid, wind, .. } => {
                let mut cloth = Cloth::cape(at, size[0], size[1], grid[0] as usize, grid[1] as usize);
                cloth.wind = KVec3::new(wind[0], wind[1], wind[2]);
                State::Cape(cloth)
            }
            EffectKind::Debris { count, power, gravity, .. } => {
                let mut world = World::new();
                world.gravity = KVec3::new(0.0, -gravity, 0.0);
                for body in spawn_debris(at, *count as usize, e.seed, *power) {
                    world.add(body);
                }
                State::Debris(world)
            }
            EffectKind::Particles { .. } | EffectKind::Emitter { .. } => State::Debris(World::new()),
        }
    }

    fn step(&mut self, number: u32, at: KVec3) {
        match self {
            State::Debris(w) => w.step(FIXED_DT),
            State::Cape(c) => c.step(FIXED_DT, at, number as f32 * FIXED_DT),
        }
    }
}

/// States of one simulation: one per second, and the last one asked for.
struct Run {
    effect: Effect,
    at: KVec3,
    seconds: BTreeMap<u32, State>,
    last: (u32, State),
}

const PER_SECOND: u32 = 120;
/// Simulations kept, for all open projects together.
const RUNS: usize = 32;

fn state_at(e: &Effect, at: KVec3, steps: u32) -> State {
    static STORE: Mutex<Vec<Run>> = Mutex::new(Vec::new());
    // When and under which name an effect runs does not change how it moves.
    let effect = Effect { name: String::new(), start: 0.0, seconds: 0.0, ..e.clone() };
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let known = store.iter().position(|r| r.effect == effect && r.at == at);
    let mut run = match known {
        Some(i) => store.remove(i),
        None => {
            let first = State::new(e, at);
            Run { effect, at, seconds: BTreeMap::from([(0, first.clone())]), last: (0, first) }
        }
    };
    let (n, state) = run.seconds.range(..=steps).next_back().map(|(n, s)| (*n, s)).expect("step 0 is always there");
    if run.last.0 > steps || run.last.0 < n {
        run.last = (n, state.clone());
    }
    let (done, state) = &mut run.last;
    while *done < steps {
        state.step(*done, at);
        *done += 1;
        if done.is_multiple_of(PER_SECOND) {
            run.seconds.insert(*done, state.clone());
        }
    }
    let out = run.last.1.clone();
    store.push(run);
    if store.len() > RUNS {
        store.remove(0);
    }
    out
}

/// Particles and debris share one mesh and are scaled, so that the graphics
/// card does not get new triangles for every frame.
fn show(p: &mut Project, e: &Effect, top: &KNode) {
    static PARTICLE: LazyLock<Arc<MeshAsset>> = LazyLock::new(|| asset("particle", &KMesh::sphere(1.0, 10, 7)));
    static BOX: LazyLock<Arc<MeshAsset>> = LazyLock::new(|| asset("debris", &KMesh::box_mesh(KVec3::ONE)));
    let group = p.show_node(None, Node::new(&e.name, NodeKind::Group));
    let mut shared = None;
    let mut paints: Vec<(KMaterial, studio_core::AssetId)> = Vec::new();
    for n in std::iter::once(top).chain(&top.children) {
        let (Some(mesh), Some(material)) = (&n.mesh, &n.material) else { continue };
        let mut transform = placed(&n.transform);
        let unit = match e.kind {
            EffectKind::Particles { .. } if n.name.starts_with("Particle") => Some((&PARTICLE, 1.0)),
            EffectKind::Debris { .. } => Some((&BOX, 0.5)),
            _ => None,
        };
        let mesh = match unit {
            Some((unit, half)) => {
                let (lo, hi) = mesh.bounds();
                // A coarse sphere does not reach its radius sideways; its poles do.
                let size = if half == 1.0 { Vec3::splat(hi.y) } else { vec3(hi - lo) };
                transform.scale *= size;
                *shared.get_or_insert_with(|| p.show_mesh((*unit).clone()))
            }
            None => p.show_mesh(asset(&n.name, mesh)),
        };
        let known = paints.iter().find(|(m, _)| m == material).map(|(_, id)| *id);
        let material = known.unwrap_or_else(|| {
            let id = p.show_material(painted(&e.name, material));
            paints.push((*material, id));
            id
        });
        p.show_node(Some(group), Node::new(&n.name, NodeKind::Mesh { mesh, material }).with_transform(transform));
    }
}

fn asset(name: &str, mesh: &KMesh) -> Arc<MeshAsset> {
    let mut data = mesh_data(mesh);
    data.fix_winding();
    let empty = || MeshAsset::imported(name, MeshData::default()).expect("an empty mesh is valid");
    // A simulation that ran away gives nothing instead of a crash.
    Arc::new(MeshAsset::imported(name, data).unwrap_or_else(|_| empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILM: &str = "let hero = studio.group(\"Hero\", at = [2, 0, 0])
let stiff = studio.object(\"Cape\", parent = hero, shape = \"cube\")
studio.effect(\"Portal\", particles = \"void_portal\", at = [0, 2, 0], seed = 3, start = 1, for = 2)
studio.effect(\"Rocks\", debris = 12, power = 3, seed = 5, start = 0.5, for = 3, color = \"stone\")
studio.effect(\"Cloak\", cape = [1.7, 2.3], wind = [1, 0, -2], of = hero, hides = stiff, at = [0, 2.7, -0.3], for = 9)
";

    fn film() -> Project {
        let stage = killer_vm::run_killer_stage(FILM).unwrap();
        assert_eq!(killer_vm::run_killer_stage(&stage.to_killer()).unwrap(), stage);
        crate::build(&stage, BTreeMap::new()).unwrap()
    }

    #[test]
    fn effects_run_in_their_time_and_leave_the_project_alone() {
        let p = film();
        let shown = |t: f32| {
            let f = frame_at(&p, t).first;
            f.scene().validate().unwrap();
            ["Portal", "Rocks", "Cloak"].map(|n| f.scene().find_by_name(n).is_some())
        };
        assert_eq!(shown(0.2), [false, false, true]);
        assert_eq!(shown(1.5), [true, true, true]);
        assert_eq!(shown(3.4), [false, true, true]);
        let f = frame_at(&p, 1.5).first;
        assert!(!f.scene().get(NodeId(2)).unwrap().visible, "the stiff cape is hidden");
        let cloak = f.scene().find_by_name("Cloak").unwrap();
        let b = f.bounds(&[cloak]);
        assert!((b.center().x - 2.0).abs() < 1.5 && b.max.y < 3.0, "{b:?} hangs on the hero");
        assert_eq!(p, film());
    }

    #[test]
    fn c4_effects_are_the_same_every_time() {
        let p = film();
        let wanted: Vec<Frame> = [2.0, 0.7, 1.4].iter().map(|t| frame_at(&p, *t)).collect();
        for (t, want) in [2.0, 0.7, 1.4].iter().zip(&wanted).rev() {
            assert_eq!(frame_at(&p, *t), *want);
        }
    }

    #[test]
    fn c4_continued_simulations_equal_fresh_ones() {
        let p = film();
        let mut rng = studio_core::testkit::Rng::new(3);
        for e in &p.timeline().effects {
            for _ in 0..25 {
                let (local, at) = (rng.range(0.0, 4.0), KVec3::new(1.0, 2.0, 0.5));
                let got = simulate(e, local, at).unwrap();
                let fresh = match &e.kind {
                    EffectKind::Particles { .. } | EffectKind::Emitter { .. } => continue,
                    EffectKind::Debris { count, power, gravity, color } => {
                        let mut world = World::new();
                        world.gravity = KVec3::new(0.0, -gravity, 0.0);
                        for b in spawn_debris(at, *count as usize, e.seed, *power) {
                            world.add(b);
                        }
                        world.advance(local);
                        debris_node(&world.bodies, killer_color(*color))
                    }
                    EffectKind::Cape { size, grid, wind, color, .. } => {
                        let mut cloth = Cloth::cape(at, size[0], size[1], grid[0] as usize, grid[1] as usize);
                        cloth.wind = KVec3::new(wind[0], wind[1], wind[2]);
                        cloth.simulate_to(local, |_| at);
                        cloth.to_node_of("Cloth", cloth_surface(killer_color(*color)))
                    }
                };
                assert_eq!(format!("{got:?}"), format!("{fresh:?}"), "{} at {local}", e.name);
            }
        }
    }

    #[test]
    fn scaled_particles_have_the_size_of_the_original_ones() {
        let p = film();
        let f = frame_at(&p, 1.8).first;
        let want = killer_vm::content::effect_node("void_portal", 3, 0.8, KVec3::new(0.0, 2.0, 0.0)).unwrap();
        let group = f.scene().find_by_name("Portal").unwrap();
        let shown = &f.scene().get(group).unwrap().children;
        assert_eq!(shown.len(), want.children.len());
        for (id, n) in shown.iter().zip(&want.children) {
            let b = f.bounds(&[*id]);
            let mut w = studio_core::Aabb::EMPTY;
            let t = placed(&n.transform);
            n.mesh.as_ref().unwrap().positions.iter().for_each(|v| w.include(t.matrix().transform_point3(vec3(*v))));
            // Boxes of turned rings are larger than the rings; particles are not turned.
            if n.name.starts_with("Particle") {
                assert!((b.min - w.min).length() < 1e-4 && (b.max - w.max).length() < 1e-4, "{}", n.name);
            }
        }
    }

    #[test]
    fn d2_effects_of_a_shot_follow_it() {
        use studio_core::timeline::Cut;
        use studio_core::{animation, Command};
        const SHOTS: &str = "let hero = studio.group(\"Hero\", at = [2, 0, 0])
shot \"A\" { duration 2 }
shot \"B\" {
  duration 3
  effect \"Rocks\", debris = 12, seed = 5, start = 0.5, for = 2
  effect \"Portal\", particles = \"void_portal\", of = hero, start = 1, for = 1
}
shot \"C\" { duration 1.5 }
movie { shot \"A\"  shot \"B\"  shot \"C\" }";
        let stage = killer_vm::run_killer_stage(SHOTS).unwrap();
        let p = crate::build(&stage, BTreeMap::new()).unwrap();
        // Everything the frame shows, by time in shot B.
        let seen = |p: &Project, local: f32| {
            let t = p.timeline();
            let start = t.starts()[t.cuts.iter().position(|c| c.shot == "B").unwrap()];
            let f = frame_at(p, start + local).first;
            let nodes: Vec<_> = f.scene().walk().iter().map(|v| (v.world, f.scene().get(v.id).cloned())).collect();
            (nodes, ["Rocks", "Portal"].map(|n| f.scene().find_by_name(n).is_some()))
        };
        let times = [0.25, 0.75, 1.25, 1.75, 2.75];
        let want: Vec<_> = times.iter().map(|t| seen(&p, *t)).collect();
        let here: Vec<_> = want.iter().map(|w| w.1).collect();
        assert_eq!(here, [[false, false], [true, false], [true, true], [true, true], [false, false]]);
        let same = |p: &Project| times.iter().zip(&want).for_each(|(t, w)| assert!(seen(p, *t) == *w, "at {t}"));
        let cuts = |names: &[&str]| -> Command {
            Command::SetCuts(names.iter().map(|n| Cut { shot: n.to_string(), dissolve: 0.0 }).collect())
        };
        for seconds in [0.5, 4.5] {
            let mut q = p.clone();
            let longer = studio_core::timeline::Shot::new(seconds);
            Command::PutShot { name: "A".into(), to: Some(Box::new(longer)) }.apply(&mut q).unwrap();
            same(&q);
        }
        for order in [["C", "A", "B"], ["B", "C", "A"]] {
            let mut q = p.clone();
            cuts(&order).apply(&mut q).unwrap();
            same(&q);
        }
        // Not in the other shots, and at a later time when the shot is slower.
        for t in [0.75, 1.75, 5.5, 6.25] {
            assert!(frame_at(&p, t).first.scene().find_by_name("Rocks").is_none());
        }
        let mut q = p.clone();
        animation::stretch_shot(q.timeline(), "B", 6.0).unwrap().apply(&mut q).unwrap();
        assert_eq!(
            [0.75, 1.25, 2.25, 4.75].map(|t| seen(&q, t).1),
            [[false; 2], [true, false], [true; 2], [true, false]]
        );
    }

    #[test]
    fn an_empty_shot_shows_effects_but_no_objects() {
        let text = "studio.object(\"Box\", shape = \"cube\")
shot \"A\" { duration 2  empty  effect \"Rocks\", debris = 5, for = 2 }
movie { shot \"A\" }";
        let p = crate::build(&killer_vm::run_killer_stage(text).unwrap(), BTreeMap::new()).unwrap();
        let f = frame_at(&p, 0.5).first;
        assert!(!f.scene().get(f.scene().find_by_name("Box").unwrap()).unwrap().visible);
        assert_eq!(f.scene().walk().iter().filter(|v| v.visible).count(), 6);
    }
}
