//! R13 of docs/P5_rig.md: the graphics card bends like the processor.

use killer_vm::{content, run_killer_stage};
use std::collections::BTreeMap;
use std::sync::Arc;
use studio_core::view::View;
use studio_core::{Command, MeshAsset, MeshSource, Project};
use studio_killer::film;
use studio_render::{AdapterChoice, Image, Offscreen, Overlay, SkinDraw};

const SIZE: (u32, u32) = (640, 480);

fn walker(dual: bool) -> Project {
    let text = content::text("rigs/biped.killer").unwrap()
        + r#"
        studio.object("Floor", shape = "plane", size = 6, color = [0.4, 0.4, 0.45])
        studio.light("Sun", at = [3, 6, 4], look_at = [0, 0, 0], intensity = 1.2)
        studio.stage_camera("Camera", at = [1.6, 1.5, 3.2], look_at = [0, 0.9, 0], fov = 40)
        cycle "Go" { rig "Walker"  kind "run" }
        movie { shot "Run" { duration 2  play "Go", loop } }"#;
    let mut p = studio_killer::build(&run_killer_stage(&text).unwrap(), BTreeMap::new()).unwrap();
    // Painted stripes: the paint has to go along with the skin.
    for (id, m) in p.meshes().clone() {
        if m.source == MeshSource::Imported {
            let mut data = m.data.clone();
            let stripe = |v: &[f32; 3]| if (v[1] * 8.0).fract() < 0.5 { [0.7, 0.1, 0.0, 1.0] } else { [0.0; 4] };
            data.paint = data.positions.iter().map(stripe).collect();
            let to = Some(Arc::new(MeshAsset::imported(&m.name, data).unwrap()));
            Command::PutMesh { id, to }.apply(&mut p).unwrap();
        }
    }
    let mut r = (*p.rigs()["Walker"]).clone();
    r.skins.values_mut().for_each(|s| s.dual = dual);
    Command::PutRig { name: "Walker".into(), to: Some(Arc::new(r)) }.apply(&mut p).unwrap();
    p
}

fn psnr(a: &Image, b: &Image) -> f64 {
    let sum: f64 = a.rgb.iter().zip(&b.rgb).map(|(a, b)| (*a as f64 - *b as f64).powi(2)).sum();
    10.0 * (255.0f64.powi(2) / (sum / a.rgb.len() as f64).max(1e-9)).log10()
}

#[test]
fn r13_card_and_processor_give_the_same_picture() {
    let mut r = Offscreen::new(AdapterChoice::default()).unwrap();
    for dual in [false, true] {
        let project = walker(dual);
        let mut pictures = Vec::new();
        for t in [0.1, 0.33] {
            let bent = film::frame_at(&project, t).first;
            let (id, camera) = bent.render_camera().unwrap();
            let view = View::new(bent.scene().world(id), camera, SIZE.0 as f32 / SIZE.1 as f32);
            let by_processor = r.render(&bent, &view, SIZE, &Overlay::default()).unwrap();
            let mut posed = film::posed_at(&project, t).first;
            let skins = studio_rig::bends(&mut posed);
            assert_eq!(skins.len(), 1);
            let skins = skins.into_iter();
            let draw =
                |b: studio_rig::Bent| SkinDraw { mesh: b.mesh, weights: b.weights, bones: b.bones, dual: b.dual };
            r.set_skins(skins.map(draw).collect());
            let by_card = r.render(&posed, &view, SIZE, &Overlay::default()).unwrap();
            // Without skins again: the body stands at rest.
            let at_rest = r.render(&posed, &view, SIZE, &Overlay::default()).unwrap();
            let (same, rest) = (psnr(&by_processor, &by_card), psnr(&by_processor, &at_rest));
            println!("dual {dual}, {t} s: {same:.1} dB; at rest {rest:.1} dB");
            assert!(same >= 40.0 && rest < 35.0, "{same} {rest}");
            pictures.push(by_card);
        }
        assert!(psnr(&pictures[0], &pictures[1]) < 35.0, "it moves");
    }
}
