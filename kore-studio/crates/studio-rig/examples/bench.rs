//! R12 and R13 of docs/P5_rig.md: 50,000 vertices with 4 influences.
//! `cargo run --release -p studio-rig --example bench`

use killer_vm::{content, run_killer_stage};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;
use studio_core::skeleton::{Influence, Weights};
use studio_core::view::View;
use studio_core::{Command, NodeId, NodeKind, Project};
use studio_killer::film;
use studio_render::{AdapterChoice, Offscreen, Overlay, SkinDraw};
use studio_rig::{bend, palette, Bender};

const SIZE: (u32, u32) = (1920, 1080);

fn person() -> Project {
    let body = content::text("rigs/biped.killer").expect("biped");
    // 19 capsules with 19 rings each: 140 corners around give 50,901 vertices.
    let text = body.replace("segments = 24", "segments = 140")
        + r#"
        studio.object("Floor", shape = "plane", size = 6)
        studio.light("Sun", at = [3, 6, 4], look_at = [0, 0, 0])
        studio.stage_camera("Camera", at = [1.6, 1.5, 3.2], look_at = [0, 0.9, 0], fov = 40)
        cycle "Go" { rig "Walker"  kind "run" }
        movie { shot "Run" { duration 10  play "Go", loop } }"#;
    let mut p = studio_killer::build(&run_killer_stage(&text).expect("script"), BTreeMap::new()).expect("project");
    // Every vertex gets four bones, the most there can be.
    let old = p.rigs()["Walker"].clone();
    let mut r = (*old).clone();
    let bones = r.bones.len() as u16;
    for (node, skin) in &mut r.skins {
        let NodeKind::Mesh { mesh, .. } = p.scene().get(NodeId(*node)).expect("object").kind else { continue };
        let auto = studio_rig::weights_of(&old, *node, &p.meshes()[&mesh]).expect("weights");
        let four = |v: &Influence| {
            let own: Vec<(u16, f32)> = v.bones.into_iter().zip(v.weights).filter(|(_, w)| *w > 0.0).collect();
            let more = (0..bones).filter(|b| own.iter().all(|(o, _)| o != b)).take(4 - own.len());
            let more: Vec<(u16, f32)> = more.map(|b| (b, 0.001)).collect();
            Influence::from_any(own.into_iter().chain(more), 0)
        };
        let all: Vec<Influence> = auto.iter().map(four).collect();
        assert!(all.iter().all(|v| v.weights[3] > 0.0));
        skin.weights = Weights::Stored(all);
    }
    Command::PutRig { name: "Walker".into(), to: Some(Arc::new(r)) }.apply(&mut p).expect("rig");
    p
}

fn time(id: &str, what: &str, limits: (f64, f64), mut f: impl FnMut(usize)) {
    (0..20).for_each(&mut f);
    let mut ms: Vec<f64> = (0..300)
        .map(|i| {
            let start = Instant::now();
            f(i);
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    let (median, p95) = (ms[150], ms[285]);
    let verdict = if median <= limits.0 && p95 <= limits.1 { "PASS" } else { "MISS" };
    println!("{id}  {verdict}  {what}: median {median:.2} ms, p95 {p95:.2} ms");
}

fn main() {
    const NONE: f64 = f64::INFINITY;
    let p = person();
    let rig = p.rigs()["Walker"].clone();
    let node = *rig.skins.keys().next().expect("skin");
    let NodeKind::Mesh { mesh, .. } = p.scene().get(NodeId(node)).expect("object").kind else { return };
    let mesh = p.meshes()[&mesh].clone();
    let weights = studio_rig::weights_of(&rig, node, &mesh).expect("weights");
    assert!(weights.len() >= 50_000);
    println!("{} vertices, {} triangles, {} bones", weights.len(), mesh.data.triangle_count(), rig.bones.len());
    let bones = palette(&film::posed_at(&p, 0.2).first, &rig, node).expect("palette");
    for (dual, what, limit) in [(false, "linear blend, processor", 4.0), (true, "dual quaternion, processor", 8.0)] {
        time("R12", what, (limit, NONE), |_| drop(black_box(bend(&mesh.data, &weights, &Bender::new(&bones, dual)))));
    }
    time("---", "pose and IK alone", (NONE, NONE), |i| drop(black_box(film::posed_at(&p, i as f32 / 30.0))));
    let mut r = Offscreen::new(AdapterChoice::HighPerformance).expect("adapter");
    println!("adapter: {}", r.gpu.description);
    let view = |p: &Project| {
        let (id, c) = p.render_camera().expect("camera");
        View::new(p.scene().world(id), c, SIZE.0 as f32 / SIZE.1 as f32)
    };
    time("R12", "whole frame 1920x1080, skin on the processor", (16.7, 25.0), |i| {
        let f = film::frame_at(&p, i as f32 / 30.0).first;
        r.draw(&f, &view(&f), SIZE, &Overlay::default()).expect("draw");
    });
    time("R13", "whole frame 1920x1080, skin on the graphics card", (8.0, 16.7), |i| {
        let mut f = film::posed_at(&p, i as f32 / 30.0).first;
        let draw = |b: studio_rig::Bent| SkinDraw { mesh: b.mesh, weights: b.weights, bones: b.bones, dual: b.dual };
        let skins = studio_rig::bends(&mut f).into_iter().map(draw).collect();
        r.set_skins(skins);
        r.draw(&f, &view(&f), SIZE, &Overlay::default()).expect("draw");
    });
}
