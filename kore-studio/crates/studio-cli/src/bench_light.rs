//! Measurements for the speed targets in `docs/P5_light.md`.

use std::time::Instant;
use studio_core::testkit::{heavy_project, Rng};
use studio_core::timeline::{Effect, EffectKind};
use studio_core::view::View;
use studio_core::{Command, Light, NodeId, NodeKind, Project, Subtree};
use studio_killer::film;
use studio_render::{AdapterChoice, Offscreen, Overlay, Stats};

type Error = Box<dyn std::error::Error>;

const SIZE: (u32, u32) = (1920, 1080);

/// 2 point lights and 3 spots with shadows, 3 lamps without.
const LAMPS: &str = r#"
for i in range(2) {
  studio.light("Point " + i, kind = "point", lumens = 4000, kelvin = 2700, at = [i * 6 - 3, 3, 1])
}
for i in range(3) {
  studio.light("Spot " + i, kind = "spot", lumens = 9000, cone = 55, at = [i * 4 - 4, 6, 5], look_at = [i * 3 - 3, 0, 0])
}
for i in range(3) {
  studio.light("Fill " + i, kind = "point", lumens = 900, kelvin = 6000, at = [i * 4 - 4, 2, -4], shadow = false)
}
studio.emitter("snow", "flake", rate = 25000, from = "box", area = [12, 4, 12], spread = 180, life = [4, 4], speed = [0, 0.3],
  drag = 0.5, gravity = 0.4, turbulence = 0.4, size = 0.012, alpha = [0, 0.8, 0.8, 0], lit = 1, glow = 0.1)
"#;

/// The heavy test scene, lit by 8 lamps, with 100,000 particles.
pub fn scene() -> Result<Project, Error> {
    let mut p = heavy_project(100_000);
    let extra = studio_killer::project_from_script(LAMPS)?;
    let suns: Vec<NodeId> = p.scene().iter().filter(|(_, n)| n.kind.label() == "Light").map(|(id, _)| id).collect();
    for node in suns {
        Command::SetVisible { node, to: false }.apply(&mut p)?;
    }
    for (_, node) in extra.scene().iter() {
        let tree = Subtree::single(p.scene().next_id(), node.clone());
        Command::Insert { parent: None, index: 0, tree }.apply(&mut p)?;
    }
    for (name, layers) in &extra.timeline().recipes {
        Command::PutRecipe { name: name.clone(), to: Some(layers.clone()) }.apply(&mut p)?;
    }
    let kind = EffectKind::Emitter { recipe: "snow".into(), scale: 1.0, strength: 1.0 };
    let snow =
        Effect { name: "Snow".into(), start: 0.0, seconds: 60.0, seed: 1, at: [0.0, 2.5, 0.0], follow: None, kind };
    Command::SetEffects(vec![snow]).apply(&mut p)?;
    Ok(p)
}

/// Median and 95th percentile of whole frames, and the median of the pose.
fn measure(p: &Project, r: &mut Offscreen) -> Result<(f64, f64, f64, Stats), Error> {
    let (id, camera) = p.render_camera().ok_or("no camera")?;
    let view = View::new(p.scene().world(id), camera, 16.0 / 9.0);
    let mut rng = Rng::new(8);
    let (mut all, mut pose) = (Vec::new(), Vec::new());
    let mut stats = Stats::default();
    for i in 0..220 {
        let t = rng.range(5.0, 50.0);
        let start = Instant::now();
        let frame = film::frame_at(p, t);
        let posed = start.elapsed().as_secs_f64() * 1e3;
        stats = r.draw(&frame.first, &view, SIZE, &Overlay::default())?;
        // The first ones upload meshes and make buffers.
        if i >= 20 {
            all.push(start.elapsed().as_secs_f64() * 1e3);
            pose.push(posed);
        }
    }
    all.sort_by(f64::total_cmp);
    pose.sort_by(f64::total_cmp);
    Ok((all[all.len() / 2], all[all.len() * 95 / 100], pose[pose.len() / 2], stats))
}

pub fn run() -> Result<(), Error> {
    let p = scene()?;
    let mut r = Offscreen::new(AdapterChoice::HighPerformance)?;
    println!("adapter: {}", r.gpu.description);
    let (median, p95, pose, stats) = measure(&p, &mut r)?;
    let verdict = if median <= 33.3 && p95 <= 50.0 { "PASS" } else { "MISS" };
    println!(
        "R1  {verdict}  {} particles, 8 lamps, {} triangles, 1920x1080: median {median:.2} ms, p95 {p95:.2} ms (particle maths {pose:.2} ms)",
        stats.particles, stats.triangles
    );
    if stats.lights_dropped + stats.shadows_dropped > 0 {
        return Err(format!("not all lamps were used: {stats:?}").into());
    }
    // What costs what.
    let mut no_particles = p.clone();
    Command::SetEffects(Vec::new()).apply(&mut no_particles)?;
    let mut no_shadows = no_particles.clone();
    let lamps: Vec<_> = no_shadows.scene().iter().map(|(id, n)| (id, n.kind)).collect();
    for (node, kind) in lamps {
        if let NodeKind::Light(l) = kind {
            let to = NodeKind::Light(Light { casts_shadow: false, ..l });
            Command::SetKind { node, to }.apply(&mut no_shadows)?;
        }
    }
    for (what, p) in [("without particles", &no_particles), ("and without shadows", &no_shadows)] {
        let (median, p95, ..) = measure(p, &mut r)?;
        println!("--  {what}: median {median:.2} ms, p95 {p95:.2} ms");
    }
    Ok(())
}
