//! The demo of docs/P5_light.md, as a user runs it.

use std::process::Command;

fn hashes(more: &[&str]) -> Vec<String> {
    let film = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/night_shot.killer");
    let out = Command::new(env!("CARGO_BIN_EXE_kore-studio-cli"))
        .args(["movie", film, "--size", "240x136", "--hash"])
        .args(more)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    text.lines().filter(|l| l.contains("frame_")).map(|l| l[..64].to_string()).collect()
}

#[test]
fn p1_two_processes_render_the_same_night() {
    // Around the explosion, where everything runs at once.
    let some = ["--from", "4", "--frames", "6"];
    let (a, b) = (hashes(&some), hashes(&some));
    assert_eq!((a.len(), &a), (6, &b));
    assert!(a.windows(2).all(|w| w[0] != w[1]));
}

#[test]
fn k1_the_demo_is_a_project_with_stable_text() {
    let text =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/night_shot.killer")).unwrap();
    let p = studio_killer::project_from_script(&text).unwrap();
    let saved = studio_killer::to_killer(&p);
    let again = studio_killer::project_from_script(&saved).unwrap();
    assert_eq!(again, p);
    assert_eq!(studio_killer::to_killer(&again), saved);
    assert_eq!(studio_core::animation::film_frames(&p), 180);
}
