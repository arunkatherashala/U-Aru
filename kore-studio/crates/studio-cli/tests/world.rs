//! The rolling fruit film: tests W1, W5, W15 and W16 of docs/P5_world.md with the real program.

use std::path::{Path, PathBuf};
use std::process::Command;
use studio_core::{animation, Project};
use studio_import::killer::KillerScene;
use studio_killer::film;
use studio_project::{decode, encode};

fn demo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rolling_fruit.killer")
}

fn cli(args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_kore-studio-cli")).args(args).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{args:?}\n{text}");
    text
}

fn open() -> Project {
    let mut p = Project::new("fruit");
    KillerScene::open(&demo()).unwrap().import_movie(&p).unwrap().command.apply(&mut p).unwrap();
    p
}

#[test]
fn w1_w5_four_processes_make_the_same_ground_and_the_same_keys() {
    let demo = demo();
    let args = ["world", demo.to_str().unwrap(), "--hash"];
    let first = cli(&args);
    println!("{first}");
    assert!(first.contains("  terrain") && first.contains("  keys of \"Roll\""));
    for _ in 0..3 {
        assert_eq!(cli(&args), first);
    }
}

#[test]
fn w15_four_processes_draw_the_same_pictures() {
    let demo = demo();
    // Hill, first hit, falling wall. The whole film is compared in the results.
    let args =
        ["movie", demo.to_str().unwrap(), "--size", "320x180", "--from", "3", "--frames", "4", "--fps", "1", "--hash"];
    let hashes = || -> Vec<String> { cli(&args).lines().filter(|l| l.contains(".png")).map(str::to_string).collect() };
    let first = hashes();
    assert_eq!(first.len(), 4);
    assert_ne!(first[0][..64], first[1][..64]);
    for _ in 0..3 {
        assert_eq!(hashes(), first);
    }
}

#[test]
fn w14_the_film_is_saved_and_loaded_without_a_change() {
    let p = open();
    let bytes = encode(&p);
    let loaded = decode(&bytes).unwrap();
    assert_eq!(loaded, p);
    assert!(encode(&loaded) == bytes);
    println!("project file: {} KB", bytes.len() / 1024);
    // Its script makes the same project again, without running the physics.
    let stage = killer_vm::run_killer_stage(&studio_killer::to_killer(&p)).unwrap();
    assert_eq!(studio_killer::build(&stage, Default::default()).unwrap(), p);
}

#[test]
fn the_wall_falls_and_the_fruit_arrives() {
    let p = open();
    let at = |t: f32| animation::frame_at(&p, t).first;
    let (start, end) = (at(0.0), at(9.9));
    let place = |p: &Project, n: &str| p.scene().world(p.scene().find_by_name(n).unwrap()).w_axis.truncate();
    let pieces = (0..60).filter(|i| {
        let name = format!("Piece {i}");
        place(&start, &name).distance(place(&end, &name)) > 0.3
    });
    let fallen = pieces.count();
    let down = (0..3).filter(|i| place(&end, &format!("Melon {i}")).y < 2.0).count();
    assert!(fallen >= 20 && down == 3, "{fallen} pieces, {down} melons");
}

/// `cargo test --release -p studio-cli --test world -- --ignored --nocapture`
#[test]
#[ignore = "measures time; run in release"]
fn w16_playback_cost() {
    let p = open();
    film::frame_at(&p, 0.0);
    let mut times: Vec<f64> = (1..=300)
        .map(|f| {
            let start = std::time::Instant::now();
            let frame = film::frame_at(&p, f as f32 / 30.0);
            assert!(frame.first.scene().len() > 500);
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!("W16 posed frame with its world: median {:.2} ms, p95 {:.2} ms", times[150], times[285]);
    assert!(times[150] <= 16.7);
}
