//! Measurements for the targets in `docs/M1_P1_P2.md`.

use std::path::Path;
use std::time::Instant;
use studio_core::testkit::{heavy_project, Rng};
use studio_core::view::{OrbitCamera, Ray};
use studio_core::{glam::Vec3, pick, Project};
use studio_import::killer::KillerScene;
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
    Ok(())
}
