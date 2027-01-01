//! Measurements for the targets in `docs/M1_P1_P2.md` and `docs/M1_P3.md`.

use std::path::Path;
use std::time::Instant;
use studio_core::animation::{film_frames, frame_at, on_node};
use studio_core::testkit::{heavy_project, random_transform, sample_project, Rng};
use studio_core::timeline::{vector, Clip, Cut, Key, Play, Property, Shot, EASES};
use studio_core::view::{OrbitCamera, Ray};
use studio_core::{glam::Vec3, pick, Command, Node, NodeId, NodeKind, Project, Subtree};
use studio_import::killer::KillerScene;
use studio_killer::film;
use studio_project::{ContainerStore, ProjectStore};
use studio_render::{AdapterChoice, Offscreen, Overlay};

type Error = Box<dyn std::error::Error>;

/// Median and 95th percentile in milliseconds.
fn summary(mut ms: Vec<f64>) -> (f64, f64) {
    ms.sort_by(f64::total_cmp);
    (ms[ms.len() / 2], ms[(ms.len() * 95 / 100).min(ms.len() - 1)])
}

fn time(runs: usize, mut f: impl FnMut() -> Result<(), Error>) -> Result<(f64, f64), Error> {
    let mut ms = Vec::new();
    for _ in 0..runs {
        let start = Instant::now();
        f()?;
        ms.push(start.elapsed().as_secs_f64() * 1e3);
    }
    Ok(summary(ms))
}

fn line(id: &str, what: &str, (median, p95): (f64, f64), limits: &[(&str, f64, f64)]) {
    let verdict = if limits.iter().all(|(_, value, limit)| value <= limit) { "PASS" } else { "MISS" };
    println!("{id}  {verdict}  {what}: median {median:.2} ms, p95 {p95:.2} ms");
}

/// Gives nodes moving places, turns and sizes: `tracks` tracks with 6 keys each
/// over 10 seconds.
fn animate(p: &mut Project, nodes: &[NodeId], tracks: usize) -> Result<(), Error> {
    let mut rng = Rng::new(9);
    let mut clip = Clip { seconds: 10.0, ..Clip::default() };
    let all = [Property::Position, Property::Rotation, Property::Scale];
    let ids = all.iter().flat_map(|property| nodes.iter().map(|n| on_node(*n, *property)));
    for id in ids.take(tracks) {
        let base = p.scene().get(NodeId(match id.target {
            studio_core::timeline::Target::Node(n) => n,
            studio_core::timeline::Target::Material(_) => 0,
        }));
        let home = base.map_or(Vec3::ZERO, |n| n.transform.translation);
        let keys = (0..6).map(|k| {
            let t = random_transform(&mut rng);
            let value = match id.property {
                Property::Position => vector((home + t.translation * 0.03).to_array()),
                Property::Rotation => t.rotation.to_array(),
                _ => vector([0.8 + 0.1 * k as f32; 3]),
            };
            Key { time: 2.0 * k as f32, value, ease: EASES[(k + tracks) % EASES.len()].1 }
        });
        clip.tracks.insert(id, keys.collect());
    }
    if clip.tracks.len() != tracks {
        return Err(format!("only {} tracks", clip.tracks.len()).into());
    }
    let shot = Shot { plays: vec![Play::new("move")], ..Shot::new(10.0) };
    Command::Batch(vec![
        Command::PutClip { name: "move".into(), to: Some(Box::new(clip)) },
        Command::PutShot { name: "shot".into(), to: Some(Box::new(shot)) },
        Command::SetCuts(vec![Cut { shot: "shot".into(), dissolve: 0.0 }]),
    ])
    .apply(p)?;
    Ok(())
}

fn timeline(battle: &Path, r: &mut Offscreen) -> Result<(), Error> {
    let mut many = sample_project("many");
    let first = many.scene().next_id().0;
    for i in 0..1700 {
        let tree = Subtree::single(NodeId(first + i), Node::new(format!("N{i}"), NodeKind::Group));
        let index = many.scene().roots().len();
        Command::Insert { parent: None, index, tree }.apply(&mut many)?;
    }
    let nodes: Vec<NodeId> = (0..1700).map(|i| NodeId(first + i)).collect();
    animate(&mut many, &nodes, 5000)?;
    let mut f = 0;
    let evaluated = time(600, || {
        f += 1;
        std::hint::black_box(frame_at(&many, f as f32 / 60.0));
        Ok(())
    })?;
    line("C9", "evaluate 5,000 tracks", evaluated, &[("median", evaluated.0, 8.0), ("p95", evaluated.1, 16.7)]);

    let mut heavy = heavy_project(100_000);
    let nodes: Vec<NodeId> = heavy.scene().iter().filter(|(_, n)| n.name.starts_with('S')).map(|(id, _)| id).collect();
    animate(&mut heavy, &nodes, nodes.len() * 3)?;
    let mut rng = Rng::new(4);
    let (id, camera) = heavy.render_camera().ok_or("no camera")?;
    let view = studio_core::view::View::new(heavy.scene().world(id), camera, 16.0 / 9.0);
    r.draw(&heavy, &view, (1920, 1080), &Overlay::default())?;
    let scrubbed = time(300, || {
        let frame = film::frame_at(&heavy, rng.range(0.0, 10.0));
        r.draw(&frame.first, &view, (1920, 1080), &Overlay::default())?;
        Ok(())
    })?;
    let what = format!("scrub 100k triangles, 1920x1080, {} moving objects", nodes.len());
    line("C10", &what, scrubbed, &[("median", scrubbed.0, 16.7), ("p95", scrubbed.1, 25.0)]);

    let mut p = Project::new("battle");
    KillerScene::open(battle)?.import_movie(&p)?.command.apply(&mut p)?;
    let mut f = 0;
    let played = time(film_frames(&p) as usize, || {
        std::hint::black_box(film::frame_at(&p, f as f32 / 30.0));
        f += 1;
        Ok(())
    })?;
    line("C11", "battle film, pose and effects", played, &[("median", played.0, 33.3)]);
    Ok(())
}

pub fn run(battle: &Path, scratch: &Path) -> Result<(), Error> {
    let heavy = heavy_project(100_000);
    println!("heavy project: {} triangles, {} nodes", heavy.visible_triangles(), heavy.scene().len());

    let store = ContainerStore;
    let dir = scratch.join("heavy");
    let save = time(20, || Ok(store.save(&dir, &heavy)?))?;
    line("A6", "save 100k triangles", save, &[("median", save.0, 500.0)]);
    let load = time(20, || Ok(store.load(&dir).map(drop)?))?;
    line("A6", "load 100k triangles", load, &[("median", load.0, 250.0)]);

    let mut imported = None;
    let import = time(5, || {
        let mut p = Project::new("battle");
        KillerScene::open(battle)?.import(&p, 3.3)?.command.apply(&mut p)?;
        imported = Some(p);
        Ok(())
    })?;
    line("B3", "import battle scene", import, &[("p95", import.1, 2000.0)]);
    let imported = imported.ok_or("no battle scene")?;
    let dir = scratch.join("battle");
    store.save(&dir, &imported)?;
    let size = std::fs::metadata(ContainerStore::project_file(&dir))?.len();
    let load = time(20, || Ok(store.load(&dir).map(drop)?))?;
    line("A6", &format!("load battle project ({:.1} MB)", size as f64 / 1e6), load, &[("median", load.0, 500.0)]);

    let mut rng = Rng::new(1);
    let picked = time(200, || {
        let origin = Vec3::new(rng.range(-6.0, 6.0), 4.0, 9.0);
        let to = Vec3::new(rng.range(-4.0, 4.0), 0.5, rng.range(-4.0, 4.0));
        std::hint::black_box(pick::pick(&heavy, Ray { origin, dir: (to - origin).normalize() }));
        Ok(())
    })?;
    line("B5", "pick in 100k triangles", picked, &[("median", picked.0, 10.0)]);

    let mut r = Offscreen::new(AdapterChoice::HighPerformance)?;
    println!("adapter: {}", r.gpu.description);
    for (id, what, project) in [("B2", "100k-triangle", &heavy), ("--", "battle", &imported)] {
        let size = (1920, 1080);
        let overlay = Overlay { grid: true, selected: Vec::new() };
        let mut camera = OrbitCamera::default();
        camera.frame(&project.bounds(&[]));
        camera.distance *= 0.6;
        // The first frame uploads the meshes.
        let mut stats = r.draw(project, &camera.view(16.0 / 9.0), size, &overlay)?;
        let frames = time(300, || {
            camera.orbit(0.02, 0.0);
            stats = r.draw(project, &camera.view(16.0 / 9.0), size, &overlay)?;
            Ok(())
        })?;
        let what =
            format!("{what} frame, 1920x1080, 4x MSAA, shadow ({} tris, {} draws)", stats.triangles, stats.draws);
        line(id, &what, frames, &[("median", frames.0, 16.7), ("p95", frames.1, 25.0)]);
    }
    timeline(battle, &mut r)
}
