//! Runs the real program.

use std::path::{Path, PathBuf};
use std::process::Command;
use studio_core::Project;
use studio_import::killer::KillerScene;
use studio_killer::film;
use studio_project::{decode, encode};
use studio_render::{AdapterChoice, Image, Offscreen};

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

/// JPEG bytes of every frame, found by walking the chunks of the file.
fn avi_frames(file: &[u8]) -> Vec<&[u8]> {
    let start = file.windows(4).position(|w| w == b"movi").unwrap() + 4;
    let (mut at, mut out) = (start, Vec::new());
    while &file[at..at + 4] == b"00dc" {
        let n = u32::from_le_bytes(file[at + 4..at + 8].try_into().unwrap()) as usize;
        out.push(&file[at + 8..at + 8 + n]);
        at += 8 + n.next_multiple_of(2);
    }
    out
}

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    let square: f64 = a.iter().zip(b).map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2)).sum();
    10.0 * (255.0f64.powi(2) / (square / a.len() as f64).max(1e-9)).log10()
}

fn battle_film() -> Project {
    let mut p = Project::new("battle");
    KillerScene::open(&battle()).unwrap().import_movie(&p).unwrap().command.apply(&mut p).unwrap();
    p
}

/// The whole 10 seconds, with few and small frames; the full-size film is
/// measured in docs/M1_P3_RESULTS.md.
#[test]
fn c12_c4_the_movie_plays_all_shots_and_its_frames_decode() {
    let d = Temp::new("movie");
    let project = d.path("battle");
    let text = ok(&["new", &project, "--from", battle().to_str().unwrap()]);
    // Three of each are posters, which the film itself does not use.
    assert!(text.contains("9 shots, 12 clips"), "{text}");
    assert!(ok(&["info", &project]).contains("film: 6 shots, 10.00 s"));
    let render = |name: &str| {
        let video = d.path(name);
        let text = ok(&["movie", &project, "--avi", &video, "--size", "320x180", "--fps", "6", "--hash"]);
        let hashes: Vec<String> = text.lines().filter(|l| l.contains(".png")).map(str::to_string).collect();
        (std::fs::read(&video).unwrap(), hashes)
    };
    let (video, hashes) = render("a.avi");
    let (again, hashes_2) = render("b.avi");
    assert_eq!(hashes.len(), 60);
    assert_eq!(hashes, hashes_2, "two processes, the same pixels");
    assert!(video == again);
    let mut different = hashes.iter().map(|h| &h[..64]).collect::<Vec<_>>();
    different.dedup();
    assert_eq!(different.len(), 60, "every frame moves");

    assert_eq!(avi_frames(&video).len(), 60);

    // At the size of the film: what is in the file is what the renderer drew.
    let p = battle_film();
    let mut r = Offscreen::new(AdapterChoice::HighPerformance).unwrap();
    let size = (1280, 720);
    for t in [0.5f32, 3.5, 8.75] {
        let video = d.path("big.avi");
        let from = t.to_string();
        let text =
            ok(&["movie", &project, "--avi", &video, "--size", "1280x720", "--from", &from, "--frames", "1", "--hash"]);
        let want = r.render_frame(&film::frame_at(&p, t), size).unwrap();
        assert!(text.contains(&studio_render::sha256_hex(&want.rgb)), "the same pixels before they were compressed");
        let file = std::fs::read(&video).unwrap();
        let mut decoder = jpeg_decoder::Decoder::new(avi_frames(&file)[0]);
        let got = decoder.decode().unwrap();
        let info = decoder.info().unwrap();
        assert_eq!((info.width, info.height), (1280, 720));
        let quality = psnr(&got, &want.rgb);
        println!("{t} s: {quality:.1} dB");
        assert!(quality >= 30.0, "{t} s: {quality}");
        let other = r.render_frame(&film::frame_at(&p, t + 1.0), size).unwrap();
        assert!(psnr(&got, &other.rgb) < quality - 6.0, "another moment is clearly different");
    }
}

#[test]
fn c6_a_dissolve_mixes_both_pictures() {
    let stage = killer_vm::run_killer_stage(
        "let a = studio.stage_camera(\"A\", at = [0, 0, 5])
         studio.object(\"Box\", shape = \"cube\", emissive = [1, 1, 1])
         let b = studio.stage_camera(\"B\", at = [0, 0, 5], look_at = [0, 9, 5])
         shot \"one\" { duration 2  camera a  backdrop \"vertical\", top = [0, 0, 0], bottom = [0, 0, 0] }
         shot \"two\" { duration 2  camera b  backdrop \"vertical\", top = [1, 0, 0], bottom = [1, 0, 0] }
         movie { shot \"one\" dissolve 1 shot \"two\" }",
    )
    .unwrap();
    let p = studio_killer::build(&stage, Default::default()).unwrap();
    let mut r = Offscreen::new(AdapterChoice::HighPerformance).unwrap();
    let mut at = |t: f32| -> Image { r.render_frame(&film::frame_at(&p, t), (64, 64)).unwrap() };
    let (before, half, after) = (at(0.5), at(1.5), at(2.5));
    for (x, y) in [(32, 32), (2, 2), (40, 30)] {
        for c in 0..3 {
            let want = (f32::from(before.pixel(x, y)[c]) + f32::from(after.pixel(x, y)[c])) / 2.0;
            assert!((f32::from(half.pixel(x, y)[c]) - want).abs() <= 1.0, "{x},{y}");
        }
    }
    assert!(before.pixel(2, 2)[0] < 10 && after.pixel(2, 2)[0] > 240);
}

#[test]
fn c13_content_files_are_read_when_the_program_runs() {
    let d = Temp::new("content");
    let own = Path::new(&d.path("killer")).to_path_buf();
    for dir in ["studio", "sets"] {
        std::fs::create_dir_all(own.join(dir)).unwrap();
    }
    // One changed set and one new set; everything else comes with the program.
    std::fs::write(
        own.join("sets/dark_castle.killer"),
        "let set = Scene()\nset.part(\"Only\", box(1, 1, 1), matte(\"red\"))",
    )
    .unwrap();
    std::fs::write(
        own.join("sets/beach.killer"),
        "let set = Scene()\nset.part(\"Sand\", disc(9, 24), matte(\"yellow\"))",
    )
    .unwrap();
    let script = |set: &str| {
        let f = d.path(&format!("{set}.killer"));
        let text = "let studio = Studio()\nstudio.environment(\"SET\")\nlet h = studio.watermelon_hero()\nstudio.play(h, \"jump\", 1)";
        std::fs::write(&f, text.replace("SET", set)).unwrap();
        f
    };
    let nodes = |set: &str, folder: Option<&Path>| {
        let project = d.path(&format!("{set}-{}", folder.is_some()));
        let mut c = Command::new(env!("CARGO_BIN_EXE_kore-studio-cli"));
        c.args(["new", &project, "--from", &script(set)]);
        folder.map(|f| c.env("KORE_STUDIO_KILLER", f));
        let o = c.output().unwrap();
        (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
    };
    let (_, plain) = nodes("dark_castle", None);
    let (_, changed) = nodes("dark_castle", Some(&own));
    let count = |t: &str| t.split(' ').next().unwrap().parse::<usize>().unwrap();
    assert!(count(&plain) > count(&changed) + 60, "{plain}\n{changed}");
    let (good, beach) = nodes("beach", Some(&own));
    assert!(good && count(&beach) == count(&changed), "{beach}");
    // A mistake in a content file is named with file and line.
    std::fs::write(own.join("sets/beach.killer"), "let set = Scene()\nset.prat(\"Sand\")").unwrap();
    std::fs::remove_dir_all(d.path("beach-true")).unwrap();
    let (good, error) = nodes("beach", Some(&own));
    assert!(!good && error.contains("sets/beach.killer, line 2:") && error.contains("did you mean 'part'?"), "{error}");
}

#[test]
fn every_script_can_have_posters_and_pictures() {
    let d = Temp::new("posters");
    let script = d.path("film.killer");
    let text = r#"
let box = studio.object("Box", shape = "cube")
let eye = studio.stage_camera("Eye", at = [0, 0, 5])
clip "Move" { duration 2  track position of box { key 0, [-9, 0, 0]  key 2, [9, 0, 0] } }
shot "Film" { duration 2  camera eye  play "Move"  picture 96, 64, at = 1 }
shot "What: a/poster?" { duration 1  camera eye  backdrop "vertical", top = "white", bottom = "white"  picture 40, 80 }
movie { shot "Film" }
"#;
    std::fs::write(&script, text).unwrap();
    let out = d.path("out");
    ok(&["posters", &script, "--out", &out]);
    let load = |name: &str| Image::load_png(&Path::new(&out).join(name)).unwrap();
    let (film, alone) = (load("Film.png"), load("What_ a_poster_.png"));
    assert_eq!((film.width, film.height, alone.width, alone.height), (96, 64, 40, 80));
    // The same picture as the film at that moment.
    let one = d.path("one.png");
    ok(&["picture", &script, &one, "--at", "1", "--size", "96x64"]);
    assert_eq!(Image::load_png(Path::new(&one)).unwrap().rgb, film.rgb);
    let (fine, said) = cli(&["posters", battle().to_str().unwrap()]);
    assert!(!fine && said.contains("--out"), "{said}");
    std::fs::write(&script, text.replace("picture 40, 80", "picture 4, 80")).unwrap();
    let (fine, said) = cli(&["posters", &script, "--out", &out]);
    assert!(!fine && said.contains("width and height must be 16 to 8192"), "{said}");
}
