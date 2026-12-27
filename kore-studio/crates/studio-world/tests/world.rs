//! Acceptance tests W1 to W4, W10, W13 and W14 of docs/P5_world.md.

use std::collections::BTreeMap;
use studio_core::glam::{Vec2, Vec3};
use studio_core::testkit::{random_command, random_project, random_world, Rng};
use studio_core::world::*;
use studio_core::{LightKind, NodeKind, Project};
use studio_world::terrain::{ground, Ground, STEPS};
use studio_world::{scatter, sky, weather};

fn meadow(seed: u32) -> Terrain {
    let t = killer_vm::content::terrain("meadow").unwrap();
    Terrain { seed, size: 160.0, cells: 256, ..t }
}

#[test]
fn w1_the_seed_alone_decides_the_ground() {
    let (a, b) = (Ground::new(meadow(7)), Ground::new(meadow(7)));
    assert_eq!(a.digest(1), b.digest(1));
    assert_eq!(a.digest(4), b.digest(4));
    assert_ne!(a.digest(1), Ground::new(meadow(8)).digest(1));
}

#[test]
fn w2_chunks_fit_together() {
    let g = Ground::new(meadow(3));
    let size = g.def.size / g.chunks_per_side() as f32;
    // Points of a chunk on the line x = `x`, skirts left out.
    let edge = |cx: u32, cz: u32, step: u32, x: f32| {
        let mut out: Vec<(u32, u32)> = Vec::new();
        for (_, m) in g.build_chunk(cx, cz, step) {
            for p in &m.positions {
                let (h, _) = g.at(p[0], p[2]);
                if p[0] == x && (p[1] - h).abs() < 1e-3 {
                    out.push((p[2].to_bits(), p[1].to_bits()));
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    };
    let x = -g.def.size * 0.5 + 2.0 * size;
    let (left, right) = (edge(1, 1, 1, x), edge(2, 1, 1, x));
    assert_eq!(left.len(), CHUNK as usize + 1);
    assert_eq!(left, right, "equal detail shares its border bit by bit");

    // With different detail the borders differ by less than the skirt is deep.
    for cz in 0..g.chunks_per_side() {
        for (cx, other) in [(0, 1), (1, 2), (2, 3)] {
            let line = -g.def.size * 0.5 + (cx + 1) as f32 * size;
            for coarse in STEPS {
                for k in 0..CHUNK {
                    let z = -g.def.size * 0.5 + (cz as f32 + k as f32 / CHUNK as f32) * size;
                    let s = coarse as f32 * g.field.cell;
                    let from = ((z + g.def.size * 0.5) / s).floor() * s - g.def.size * 0.5;
                    let (a, b) = (g.at(line, from).0, g.at(line, from + s).0);
                    let off = (g.at(line, z).0 - (a + (b - a) * (z - from) / s)).abs();
                    assert!(off < g.skirt(cx, cz) && off < g.skirt(other, cz), "gap {off}");
                }
            }
        }
    }
}

#[test]
fn w2_normals_and_layers_follow_the_rules() {
    let mut t = meadow(5);
    t.height = 26.0;
    let layer = |name: &str, slope: [f32; 2], level: [f32; 2]| Layer { slope, level, ..Layer::new(name) };
    t.layers = vec![
        Layer::new("grass"),
        layer("sand", [0.0, 90.0], [-100.0, 8.0]),
        layer("rock", [30.0, 90.0], [-1000.0, 1000.0]),
    ];
    let g = Ground::new(t);
    let (mut triangles, mut seen) = (0, [0usize; 3]);
    let mut worst = 0.0f32;
    for (cx, cz) in (0..4).flat_map(|x| (0..4).map(move |z| (x, z))) {
        for (layer, m) in g.build_chunk(cx, cz, 1) {
            m.validate().unwrap();
            for (p, n) in m.positions.iter().zip(&m.normals) {
                let n = Vec3::from(*n);
                assert!((n.length() - 1.0).abs() < 1e-3);
                // Slope of the height function, over the squares around the point.
                let c = g.field.cell;
                let half = g.def.size * 0.5;
                let h = |x: f32, z: f32| studio_world::terrain::height(&g.def, x, z);
                if p[0].abs() < half - c && p[2].abs() < half - c {
                    let dx = (h(p[0] + c, p[2]) - h(p[0] - c, p[2])) / (2.0 * c);
                    let dz = (h(p[0], p[2] + c) - h(p[0], p[2] - c)) / (2.0 * c);
                    worst = worst.max(n.angle_between(Vec3::new(-dx, 1.0, -dz)).to_degrees());
                }
            }
            for t in m.indices.chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.positions[i as usize]));
                let n = (b - a).cross(c - a).normalize();
                if n.y < 1e-3 {
                    continue; // skirt
                }
                triangles += 1;
                seen[layer] += 1;
                let (slope, level) = (n.y.min(1.0).acos().to_degrees(), (a.y + b.y + c.y) / 3.0);
                let want = if slope >= 30.0 { 2 } else { usize::from(level <= 8.0) };
                assert!(layer == want || (slope - 30.0).abs() < 0.05 || (level - 8.0).abs() < 1e-3, "{slope} {level}");
            }
        }
    }
    println!("W2 normals: worst {worst:.3} degrees; triangles per layer {seen:?}");
    assert!(worst <= 5.0);
    assert_eq!(triangles, 256 * 256 * 2, "every triangle in exactly one layer");
    assert!(seen.iter().all(|n| *n > 100));
}

/// A project with this world and a camera and a sun.
fn project(world: WorldDef) -> Project {
    studio_core::testkit::sample_project("world").with_world(world).unwrap()
}

fn preset(name: &str) -> Sky {
    let all = &killer_vm::content::world_presets().unwrap().skies;
    all.iter().find(|s| s.preset == name).unwrap().clone()
}

#[test]
fn w3_skies() {
    let bright = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let looks = ["day", "sunset", "night"].map(|n| sky::look(&preset(n)));
    let light = looks.map(|l| bright(l.zenith) + bright(l.light) * l.light_power + l.ambient);
    println!("W3 brightness of day, sunset, night: {light:?}");
    assert!(light[0] > light[1] && light[1] > light[2]);
    for name in ["day", "morning", "sunset", "overcast"] {
        let s = preset(name);
        let mut p = project(WorldDef { sky: Some(s.clone()), ..WorldDef::default() });
        studio_world::show(&mut p, 0.0);
        let mut suns = p.scene().walk().into_iter().filter(|v| {
            matches!(p.scene().get(v.id).unwrap().kind, NodeKind::Light(l) if l.kind == LightKind::Directional && l.casts_shadow)
        });
        let to_sun = suns.next().unwrap().world.z_axis.truncate().normalize();
        let angle = to_sun.angle_between(sky::direction(s.sun[0], s.sun[1])).to_degrees();
        assert!(angle <= 0.1, "{name}: {angle}");
        assert!(suns.next().is_none(), "the sun of the scene is used, not a second one");
        let air = p.settings().atmosphere.unwrap();
        assert_eq!((air.fog, air.fog_start), (s.fog, s.fog_start));
        p.settings().validate().unwrap();
        p.scene().validate().unwrap();
    }
    assert!(sky::look(&preset("night")).to_light.y > 0.0, "the moon shines from above");
}

#[test]
fn w4_scatter_keeps_its_rules() {
    let t = meadow(2);
    let g = ground(&t);
    let mut s = Scatter::new("Trees", "tree");
    (s.density, s.spacing, s.slope, s.level) = (0.05, 2.0, [2.0, 14.0], [2.0, 6.0]);
    (s.scale, s.avoid) = ([0.5, 0.9], vec![[0.0, 0.0, 20.0], [40.0, 10.0, 12.0]]);
    let places = scatter::places(Some(&t), &s);
    assert!(places.len() > 50, "{}", places.len());
    for (i, p) in places.iter().enumerate() {
        let at = p.transform.translation;
        let (h, n) = g.at(at.x, at.z);
        assert!((at.y - h).abs() < 1e-4 && (2.0..=6.0).contains(&h));
        assert!((2.0..=14.0).contains(&n.y.acos().to_degrees()));
        assert!((0.5..=0.9).contains(&p.transform.scale.x) && p.variant < s.variants);
        let flat = Vec2::new(at.x, at.z);
        assert!(s.avoid.iter().all(|a| flat.distance(Vec2::new(a[0], a[1])) >= a[2]));
        let near = |q: &scatter::Place| flat.distance(Vec2::new(q.transform.translation.x, q.transform.translation.z));
        assert!(places[..i].iter().all(|q| near(q) >= 2.0));
    }
    // A fresh search, not the kept one.
    let again = scatter::places(Some(&Terrain { name: "other".into(), ..t.clone() }), &s);
    assert_eq!(*places, *again);

    let free =
        Scatter { spacing: 0.0, slope: [0.0, 90.0], level: [-1e4, 1e4], density: 0.1, avoid: vec![], ..s.clone() };
    let count = scatter::places(Some(&t), &free).len() as f32;
    println!("W4 density: {count} pieces, asked for {}", 0.1 * 160.0 * 160.0);
    assert!((count / (0.1 * 160.0 * 160.0) - 1.0).abs() <= 0.1);
    let round = Scatter { area: [20.0, -10.0, 15.0], ..free };
    for p in scatter::places(None, &round).iter() {
        let at = p.transform.translation;
        assert!(Vec2::new(at.x - 20.0, at.z + 10.0).length() <= 15.001 && at.y == 0.0);
    }
}

#[test]
fn weather_moves_with_time_and_stays_around_the_camera() {
    let rain =
        killer_vm::content::world_presets().unwrap().weather.iter().find(|w| w.preset == "rain").unwrap().clone();
    let w = Weather { start: 1.0, seconds: 5.0, ..rain };
    let eye = Vec3::new(3.0, 10.0, -4.0);
    assert!(weather::pieces(&w, 0.5, eye).is_empty() && weather::pieces(&w, 6.5, eye).is_empty());
    let (a, b) = (weather::pieces(&w, 2.0, eye), weather::pieces(&w, 2.01, eye));
    assert_eq!(a, weather::pieces(&w, 2.0, eye));
    assert_eq!(a.len(), w.count as usize);
    assert!(a.iter().all(|p| (p.x - eye.x).abs() <= 15.5 && (p.y - eye.y).abs() <= 8.5));
    let fell = a.iter().zip(&b).filter(|(a, b)| a.y > b.y).count();
    assert!(fell > a.len() * 9 / 10);
    // The camera moves, the drops do not.
    let c = weather::pieces(&w, 2.0, eye + Vec3::X * 0.5);
    let same = a.iter().zip(&c).filter(|(a, c)| a.distance(**c) < 1e-3).count();
    assert!(same > a.len() * 9 / 10, "{same}");
    weather::mesh(&w, 2.0, eye).validate().unwrap();
}

#[test]
fn w13_random_worlds_go_through_text_unchanged() {
    let mut full = 0;
    for seed in 0..200 {
        let mut r = Rng::new(seed + 900);
        let mut p = random_project(seed);
        for _ in 0..12 {
            let w = random_world(&p, &mut r);
            p = p.clone().with_world(w).unwrap_or(p);
        }
        full += usize::from(!p.world().bodies.is_empty() && p.world().terrain.is_some());
        let stage = killer_vm::stage::StageDef {
            world: p.world().clone(),
            timeline: p.timeline().clone(),
            nodes: Vec::new(),
            ..Default::default()
        };
        // Bodies need their nodes: groups in their place are enough here.
        let nodes = p.world().nodes().chain(tracked(&p)).chain(cameras(&p)).collect::<std::collections::BTreeSet<_>>();
        let stage = with_nodes(stage, &p, nodes);
        let text = stage.to_killer();
        let back = killer_vm::run_killer_stage(&text).unwrap_or_else(|e| panic!("seed {seed}: {e}\n{text}"));
        assert_eq!(back.world, stage.world, "seed {seed}");
        assert_eq!(back.to_killer(), text, "seed {seed}");
    }
    assert!(full > 60, "{full}");
}

fn tracked(p: &Project) -> impl Iterator<Item = u64> + '_ {
    p.scene().iter().map(|(id, _)| id.0)
}
fn cameras(p: &Project) -> impl Iterator<Item = u64> + '_ {
    p.timeline().shots.values().filter_map(|s| s.camera)
}

fn with_nodes(
    mut s: killer_vm::stage::StageDef,
    p: &Project,
    ids: std::collections::BTreeSet<u64>,
) -> killer_vm::stage::StageDef {
    use killer_vm::stage::*;
    s.timeline.clips.values_mut().for_each(|c| c.tracks.clear());
    s.timeline.effects.clear();
    for id in ids {
        let camera = matches!(p.scene().get(studio_core::NodeId(id)).unwrap().kind, NodeKind::Camera(_));
        let kind = if camera {
            StageKind::Camera { fov: 40.0, near: 0.1, lens: Default::default() }
        } else {
            StageKind::Group
        };
        let (position, rotation, scale) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
        s.nodes.push(StageNode { id, name: "n".into(), parent: None, position, rotation, scale, visible: true, kind });
    }
    s
}

#[test]
fn w14_undo_and_redo_of_worlds() {
    let mut edits = 0;
    for seed in 0..200 {
        let mut r = Rng::new(seed);
        let mut p = random_project(seed + 5000);
        let first = p.clone();
        let mut h = studio_core::History::default();
        for _ in 0..60 {
            let c = if r.below(2) == 0 {
                studio_core::Command::SetWorld(Box::new(random_world(&p, &mut r)))
            } else {
                random_command(&p, &mut r)
            };
            let before = p.clone();
            let is_world = matches!(c, studio_core::Command::SetWorld(_));
            match h.run(&mut p, "edit", c) {
                Ok(()) => edits += usize::from(is_world),
                Err(_) => assert_eq!(p, before, "a refused edit changes nothing"),
            }
        }
        let last = p.clone();
        while h.undo(&mut p).is_some() {}
        assert_eq!(p, first, "seed {seed}");
        while h.redo(&mut p).is_some() {}
        assert_eq!(p, last, "seed {seed}");
    }
    println!("W14: {edits} edits of worlds");
    assert!(edits > 2000, "{edits}");
}

const FALL: &str = r#"
let floor = studio.object("Floor", shape = "plane", size = 20)
let stand = studio.group("Stand", at = [1, 0, 0], rotate = [0, 30, 0])
let ball = studio.object("Ball", parent = stand, shape = "sphere", size = 0.3, at = [0, 2, 0])
let box = studio.object("Box", shape = "cube", at = [0, 1, 0], rotate = [20, 10, 5], scale = [1, 0.5, 0.6])
let pusher = studio.object("Pusher", shape = "cube", at = [-3, 0.5, 0])
body floor { kind "fixed" }
body ball { bounce 0.6 spin [0, 3, 1] }
body box { }
body pusher { kind "moved" }
clip "Push" { track position of pusher { key 0, [-4, 0.5, 0]  key 1, [-4, 0.5, 0]  key 3, [0.5, 0.5, 0] } }
simulate "Fall" { duration 4  follow "Push" }
shot "One" { duration 4  play "Push"  play "Fall" }
movie { shot "One" }
"#;

fn built(text: &str) -> Project {
    // As studio-killer builds it; that crate is above this one.
    let stage = killer_vm::run_killer_stage(text).unwrap();
    let mut p = Project::new("bake");
    let mut ids = BTreeMap::new();
    for m in &stage.meshes {
        use killer_vm::stage::StageShape as S;
        use studio_core::Primitive as P;
        let shape = match m.shape {
            S::Cube { size } => P::Cube { size },
            S::Sphere { radius, segments, rings } => P::Sphere { radius, segments, rings },
            S::Plane { size, subdivisions } => P::Plane { size, subdivisions },
            _ => unreachable!(),
        };
        let to = Some(std::sync::Arc::new(studio_core::MeshAsset::primitive(shape)));
        studio_core::Command::PutMesh { id: studio_core::AssetId(m.id), to }.apply(&mut p).unwrap();
    }
    for m in &stage.materials {
        let to = Some(studio_core::Material::default());
        studio_core::Command::PutMaterial { id: studio_core::AssetId(m.id), to }.apply(&mut p).unwrap();
    }
    for n in &stage.nodes {
        use killer_vm::stage::StageKind as K;
        let kind = match n.kind {
            K::Object { mesh, material } => {
                NodeKind::Mesh { mesh: studio_core::AssetId(mesh), material: studio_core::AssetId(material) }
            }
            _ => NodeKind::Group,
        };
        let transform = studio_core::Transform {
            translation: Vec3::from(n.position),
            rotation: studio_core::glam::Quat::from_array(n.rotation),
            scale: Vec3::from(n.scale),
        };
        let node = studio_core::Node::new(&n.name, kind).with_transform(transform);
        let parent = n.parent.map(studio_core::NodeId);
        let index = p.scene().siblings(parent).unwrap().len();
        let tree = studio_core::Subtree::single(studio_core::NodeId(n.id), node);
        studio_core::Command::Insert { parent, index, tree }.apply(&mut p).unwrap();
        ids.insert(n.name.clone(), n.id);
    }
    for (name, c) in &stage.timeline.clips {
        let to = Some(Box::new(c.clone()));
        studio_core::Command::PutClip { name: name.clone(), to }.apply(&mut p).unwrap();
    }
    for (name, s) in &stage.timeline.shots {
        let to = Some(Box::new(s.clone()));
        studio_core::Command::PutShot { name: name.clone(), to }.apply(&mut p).unwrap();
    }
    studio_core::Command::SetCuts(stage.timeline.cuts.clone()).apply(&mut p).unwrap();
    p.with_world(stage.world).unwrap()
}

#[test]
fn w10_the_baked_clip_is_the_simulation() {
    let mut p = built(FALL);
    // The same bake with every key kept is the simulation itself.
    let exact = studio_world::bake::bake_exact(&p, "Fall").unwrap();
    let baked = studio_world::bake_missing(&p).unwrap();
    assert_eq!(baked.len(), 1);
    let b = &baked[0];
    b.command().apply(&mut p).unwrap();
    let all: usize = exact.clip.tracks.values().map(Vec::len).sum();
    println!("W10: {} keys of {all}", b.keys);
    assert!(b.keys < all, "keys on the way are left out");
    let mut q = p.clone();
    exact.command().apply(&mut q).unwrap();
    let pose = |p: &Project, f: u32| studio_core::animation::frame_at(p, f as f32 / 30.0).first;
    let mut frames: Vec<Project> = Vec::new();
    let (mut worst, mut turn) = (0.0f32, 0.0f32);
    for f in 0..120 {
        let (a, b) = (pose(&p, f), pose(&q, f));
        for name in ["Ball", "Box"] {
            let id = a.scene().find_by_name(name).unwrap();
            let [(_, qa, ta), (_, qb, tb)] = [&a, &b].map(|p| p.scene().world(id).to_scale_rotation_translation());
            worst = worst.max(ta.distance(tb));
            turn = turn.max((2.0 * (qa * qb.inverse()).xyz().length()).to_degrees());
        }
        frames.push(a);
    }
    println!("W10: at most {:.3} mm and {turn:.4} degrees off", worst * 1e3);
    assert!(worst <= 0.001 && turn <= 0.1);
    let mut r = Rng::new(4);
    for _ in 0..200 {
        let f = r.below(120);
        assert_eq!(pose(&p, f as u32), frames[f]);
    }
    // It fell on the floor, and the pusher moved the box.
    let end = &frames[119];
    let at = |n: &str| end.scene().world(end.scene().find_by_name(n).unwrap()).w_axis.truncate();
    assert!((at("Ball").y - 0.3).abs() < 0.03, "{}", at("Ball"));
    assert!(at("Box").x > 0.8, "{}", at("Box"));
    assert!(b.overlap < 0.02);
}

#[test]
fn bodies_below_bodies_and_empty_ones_are_refused() {
    let e = |t: &str| {
        let p = built(&format!(
            "let g = studio.group(\"g\")\nlet c = studio.object(\"c\", parent = g, shape = \"cube\")\n{t}"
        ));
        studio_world::bake_missing(&p).unwrap_err()
    };
    assert!(e("body g { }\nbody c { }\nsimulate \"s\" { duration 1 }").contains("both have a body"));
    let empty = built("let g = studio.group(\"g\")\nbody g { }\nsimulate \"s\" { duration 1 }");
    assert!(studio_world::bake_missing(&empty).unwrap_err().contains("shows nothing"));
}

/// `cargo test --release -p studio-world -- --ignored --nocapture`
#[test]
#[ignore = "measures time; run in release"]
fn w12_a_million_points_of_ground() {
    let t = Terrain { cells: 1024, size: 1000.0, ..meadow(1) };
    let mut times: Vec<f64> = (0..5)
        .map(|_| {
            let start = std::time::Instant::now();
            let g = Ground::new(t.clone());
            let chunks = g.build_all(|_, _| 1);
            let points: usize = g.field.heights.len();
            assert!(points >= 1_000_000 && chunks.len() == 256);
            start.elapsed().as_secs_f64()
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!("W12 terrain with 1,050,625 points: median {:.3} s, slowest {:.3} s", times[2], times[4]);
    assert!(times[2] <= 1.0);
}
