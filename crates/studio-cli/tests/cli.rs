//! Runs the real program.

use std::path::{Path, PathBuf};
use std::process::Command;
use studio_core::Project;
use studio_import::killer::KillerScene;
use studio_project::{decode, encode};

fn battle() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fruit_wars_battle10s.killer")
}

fn cli(args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_kore-studio-cli")).args(args).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
    (o.status.success(), text)
}

fn ok(args: &[&str]) -> String {
    let (success, text) = cli(args);
    assert!(success, "{args:?}\n{text}");
    text
}

struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Temp {
        let d = std::env::temp_dir().join(format!("kore-studio-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Temp(d)
    }
    fn path(&self, p: &str) -> String {
        self.0.join(p).to_string_lossy().into_owned()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a2_battle_project_round_trip_is_byte_identical() {
    let mut p = Project::new("battle");
    KillerScene::open(&battle()).unwrap().import(&p, 3.3).unwrap().command.apply(&mut p).unwrap();
    let first = encode(&p);
    let loaded = decode(&first).unwrap();
    assert_eq!(loaded, p);
    assert!(encode(&loaded) == first);
}

#[test]
fn b1_two_processes_give_the_same_png_hashes() {
    let d = Temp::new("hash");
    let project = d.path("film");
    ok(&["new", &project, "--name", "Film"]);
    assert!(!cli(&["new", &project]).0, "an existing project is never replaced");
    let battle = battle();
    ok(&["import", &project, battle.to_str().unwrap(), "--at", "3.3"]);
    let hashes = |out: &str| {
        let out = d.path(out);
        let text =
            ok(&["render", &project, "--out", &out, "--size", "640x360", "--frames", "3", "--orbit", "30", "--hash"]);
        text.lines().filter(|l| l.contains(".png")).map(str::to_string).collect::<Vec<_>>()
    };
    let (a, b) = (hashes("a"), hashes("b"));
    assert_eq!(a.len(), 3);
    assert_eq!(a, b);
    assert_ne!(a[0][..64], a[1][..64], "the camera moves");
}

#[test]
fn script_export_play_and_video() {
    let d = Temp::new("video");
    let project = d.path("film");
    ok(&["new", &project]);
    let script = d.path("film.killer");
    ok(&["script", &project, &script]);
    let text = std::fs::read_to_string(&script).unwrap();
    assert!(text.starts_with("let studio = Studio()\nstudio.title(\"film\")"));

    let (frames, video) = (d.path("frames"), d.path("a.avi"));
    let battle = battle();
    #[rustfmt::skip]
    ok(&["play", battle.to_str().unwrap(), "--out", &frames, "--size", "160x90", "--from", "3", "--frames", "3",
         "--fps", "12", "--avi", &video]);
    let read = |f: &str| std::fs::read(Path::new(&frames).join(f)).unwrap();
    assert_ne!(read("frame_00000.png"), read("frame_00002.png"), "the scene moves");
    assert_eq!(&std::fs::read(&video).unwrap()[8..12], b"AVI ");
    // The same video again from the PNG files.
    let again = d.path("b.avi");
    ok(&["avi", &frames, &again, "--fps", "12"]);
    assert!(std::fs::read(&video).unwrap() == std::fs::read(&again).unwrap());
}

#[test]
fn mistakes_give_errors_not_panics() {
    let d = Temp::new("errors");
    for args in [
        &["render", "nowhere", "--out", "x"][..],
        &["render"],
        &["frobnicate"],
        &["new", "x", "--what"],
        &["import", "nowhere", "a.obj"],
    ] {
        let (success, text) = cli(args);
        assert!(!success && text.starts_with("error: ") && !text.contains("panicked"), "{args:?}: {text}");
    }
    let bad = d.path("bad.killer");
    std::fs::write(&bad, "let studio = Studio()\nstudio.titel(\"x\")").unwrap();
    let (_, text) = cli(&["play", &bad, "--out", &d.path("o")]);
    assert!(text.contains("line 2:") && text.contains("did you mean 'title'?"), "{text}");
}
