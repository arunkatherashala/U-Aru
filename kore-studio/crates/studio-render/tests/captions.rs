//! Captions on rendered frames, on the default adapter.

use std::collections::BTreeMap;
use std::time::Instant;
use studio_core::testkit::heavy_project;
use studio_core::timeline::{Caption, Cut, Entrance, Motion, Shot};
use studio_core::{Command, Project};
use studio_killer::film::frame_at;
use studio_render::{AdapterChoice, Offscreen};

fn film() -> Project {
    let text = "studio.object(\"Box\", shape = \"cube\")
studio.light(\"Sun\", at = [3, 6, 2], look_at = [0, 0, 0])
studio.stage_camera(\"Eye\", at = [2, 2, 4], look_at = [0, 0, 0])
shot \"One\" { duration 2  caption \"First\" at 0 for 2 { style \"title\" } }
shot \"Two\" { duration 2  caption \"Second\" }
movie { shot \"One\"  dissolve 1  shot \"Two\" }";
    studio_killer::build(&killer_vm::run_killer_stage(text).unwrap(), BTreeMap::new()).unwrap()
}

#[test]
fn d7_captions_are_on_the_final_frame() {
    let p = film();
    let mut r = Offscreen::new(AdapterChoice::default()).unwrap();
    let size = (320, 180);
    for t in [0.8, 1.4, 2.5] {
        let frame = frame_at(&p, t);
        assert_eq!(frame.captions.len(), if t == 1.4 { 2 } else { 1 });
        let with = r.render_frame(&frame, size).unwrap();
        // The same without the text, then the text by the function the viewport uses.
        let mut plain = frame.clone();
        plain.captions.clear();
        let mut by_hand = r.render_frame(&plain, size).unwrap();
        assert!(by_hand != with, "at {t}");
        studio_render::Captions::default().draw(&mut by_hand, &frame.captions);
        assert!(by_hand == with, "at {t}");
        let fresh = Offscreen::new(AdapterChoice::default()).unwrap().render_frame(&frame, size).unwrap();
        assert!(fresh == with, "D5, at {t}");
    }
}

/// Run with `cargo test --release -p studio-render --test captions -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement for release builds"]
fn d11_scrubbing_with_captions() {
    let mut p = heavy_project(100_000);
    let e = |motion, seconds| Entrance { motion, seconds };
    let title = killer_vm::content::caption_style("title").unwrap();
    let captions = vec![
        Caption { text: "FRUIT WARS".into(), ..title.clone() },
        Caption {
            text: "A long subtitle that takes two lines at this size, as people speak a lot".into(),
            enter: e(Motion::Fade, 2.0),
            leave: e(Motion::Rise, 2.0),
            ..Caption::default()
        },
    ];
    let shot = Shot { captions, ..Shot::new(10.0) };
    Command::Batch(vec![
        Command::PutShot { name: "s".into(), to: Some(Box::new(shot)) },
        Command::SetCuts(vec![Cut { shot: "s".into(), dissolve: 0.0 }]),
    ])
    .apply(&mut p)
    .unwrap();
    let mut r = Offscreen::new(AdapterChoice::default()).unwrap();
    let mut captions = studio_render::Captions::default();
    let mut rng = studio_core::testkit::Rng::new(4);
    let (id, camera) = p.render_camera().unwrap();
    let view = studio_core::view::View::new(p.scene().world(id), camera, 16.0 / 9.0);
    let mut run = |with: bool| {
        let mut ms: Vec<f64> = (0..300)
            .map(|_| {
                let start = Instant::now();
                let frame = frame_at(&p, rng.range(0.0, 10.0));
                r.draw(&frame.first, &view, (1920, 1080), &Default::default()).unwrap();
                if with {
                    std::hint::black_box(captions.place(&frame.captions, (1920, 1080)));
                }
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        ms.sort_by(f64::total_cmp);
        (ms[150], ms[285])
    };
    run(false);
    let (plain, with) = (run(false), run(true));
    println!("D11 without captions: median {:.2} ms, p95 {:.2} ms", plain.0, plain.1);
    println!("D11 with two captions: median {:.2} ms, p95 {:.2} ms", with.0, with.1);
    assert!(with.0 <= 16.7 && with.1 <= 25.0);
}
