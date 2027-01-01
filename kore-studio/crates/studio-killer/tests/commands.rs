//! Killer-to-Rust integration: Killer-defined editor commands run through the real undo stack.
//! Pre-registered in docs/KILLER_L2.md (T2-T9, B1-B4).

use killer_vm::commands::{CancelToken, Limits, ParamValue};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use studio_core::{History, Project};
use studio_killer::commands::KillerCommands;
use studio_killer::starter_project;

fn args(list: &[(&str, ParamValue)]) -> BTreeMap<String, ParamValue> {
    list.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}
fn num(n: f64) -> ParamValue {
    ParamValue::Num(n)
}
fn run(
    k: &KillerCommands,
    name: &str,
    a: &[(&str, ParamValue)],
    h: &mut History,
    p: &mut Project,
) -> Result<(), String> {
    k.run(name, &args(a), h, p, &CancelToken::new(), Limits::default()).map(|_| ()).map_err(|e| e.0)
}

#[test]
fn command_is_undoable() {
    let k = KillerCommands::builtin();
    let mut p = starter_project("t").unwrap();
    let mut h = History::default();
    let before = p.clone();
    let planned =
        k.run("stairs", &args(&[("steps", num(5.0))]), &mut h, &mut p, &CancelToken::new(), Limits::default()).unwrap();
    assert_eq!(planned.label, "Parametric staircase");
    assert_eq!(h.undo_len(), 1, "one command = one undo step");
    assert_eq!(h.undo_label(), Some("Parametric staircase"));
    assert_eq!(p.scene().len(), before.scene().len() + 1);
    assert!(p.scene().find_by_name("Stairs").is_some());
    let after = p.clone();
    assert!(h.undo(&mut p).is_some());
    assert_eq!(p, before, "undo restores the project exactly (nodes and assets)");
    assert!(h.redo(&mut p).is_some());
    assert_eq!(p, after, "redo restores the same result");
    assert_eq!(planned.log, vec!["Stairs: 5 steps, 168 vertices".to_string()]);
}

#[test]
fn generator_is_deterministic() {
    let k = KillerCommands::builtin();
    let p = starter_project("t").unwrap();
    let plan =
        |a: &[(&str, ParamValue)]| k.plan("stairs", &args(a), &p, &CancelToken::new(), Limits::default()).unwrap();
    let a = plan(&[("steps", num(20.0)), ("rails", ParamValue::Bool(false))]);
    let b = plan(&[("steps", num(20.0)), ("rails", ParamValue::Bool(false))]);
    assert_eq!(a.digest, b.digest);
    assert_eq!(a.vertices, 24 * 20);
    let c = plan(&[("steps", num(20.0)), ("rails", ParamValue::Bool(false)), ("rng_seed", num(8.0))]);
    assert_ne!(a.digest, c.digest, "another seed, another staircase");
    let flat =
        plan(&[("steps", num(20.0)), ("rails", ParamValue::Bool(false)), ("jitter", num(0.0)), ("rng_seed", num(8.0))]);
    let flat2 =
        plan(&[("steps", num(20.0)), ("rails", ParamValue::Bool(false)), ("jitter", num(0.0)), ("rng_seed", num(9.0))]);
    assert_eq!(flat.digest, flat2.digest, "without jitter the seed does not matter");
    // Recorded digest: a change in the generator, the RNG or the mesh ops shows up here.
    assert_eq!(a.digest, 0x489e_fbab_4728_370c, "digest of the default 20-step staircase is {:#x}", a.digest);
}

#[test]
fn command_modifies_existing_nodes() {
    let k = KillerCommands::builtin();
    let mut p = starter_project("t").unwrap();
    let mut h = History::default();
    run(&k, "stairs", &[("steps", num(3.0))], &mut h, &mut p).unwrap();
    let id = p.scene().find_by_name("Stairs").unwrap();
    let y0 = p.scene().get(id).unwrap().transform.translation.y;
    let with_stairs = p.clone();
    run(&k, "lift", &[("target", ParamValue::Text("Stairs".into())), ("dy", num(2.5))], &mut h, &mut p).unwrap();
    assert_eq!(p.scene().get(id).unwrap().transform.translation.y, y0 + 2.5);
    h.undo(&mut p);
    assert_eq!(p, with_stairs);
    // removing through a Killer command
    let mut k2 = k.clone();
    k2.add_source("command gone \"Remove it\" {\n node_remove(\"Stairs\")\n}", "gone.killer").unwrap();
    run(&k2, "gone", &[], &mut h, &mut p).unwrap();
    assert!(p.scene().find_by_name("Stairs").is_none());
    h.undo(&mut p);
    assert_eq!(p, with_stairs);
    // a node that does not exist is an error, not a crash
    let e = run(&k, "lift", &[("target", ParamValue::Text("Nope".into()))], &mut h, &mut p).unwrap_err();
    assert!(e.contains("no node named 'Nope'"), "{e}");
}

#[test]
fn save_and_load_keep_the_result() {
    let k = KillerCommands::builtin();
    let mut p = starter_project("t").unwrap();
    let mut h = History::default();
    run(&k, "stairs", &[("steps", num(30.0))], &mut h, &mut p).unwrap();
    let bytes = studio_project::encode(&p);
    let old = b"# kore-studio project\n# version: 1\n";
    assert!(bytes.starts_with(old), "without paint the file format did not change");
    let back = studio_project::decode(&bytes).unwrap();
    assert_eq!(back, p);
    // and the same through the Killer text form of the project
    let text = studio_killer::to_killer(&p);
    assert!(text.contains("Stairs"));
}

#[test]
fn errors_name_the_line() {
    let mut k = KillerCommands::default();
    k.add_source("command bad \"Bad\" {\n    param n: int = 1\n    let a = 1\n    let b = missing_name + 1\n}\ncommand stop \"Stop\" {\n\n  fail(\"no good\")\n}", "my.killer").unwrap();
    let mut p = starter_project("t").unwrap();
    let mut h = History::default();
    let e = run(&k, "bad", &[], &mut h, &mut p).unwrap_err();
    assert!(e.contains("line 4:") && e.contains("missing_name"), "{e}");
    let e = run(&k, "stop", &[], &mut h, &mut p).unwrap_err();
    assert!(e.contains("line 8:") && e.contains("no good"), "{e}");
    let e = KillerCommands::default()
        .add_source("command x \"X\" {\n param a: int = 3 in 5..1\n}", "p.killer")
        .unwrap_err()
        .0;
    assert!(e.contains("p.killer, line 2:"), "{e}");
}

#[test]
fn failed_command_changes_nothing() {
    let mut k = KillerCommands::builtin();
    k.add_source("command late \"Late failure\" {\n let m = mesh_new(\"M\")\n mesh_box(m, 0, 0, 0, 1, 1, 1)\n node_add(\"One\", mesh = m)\n node_add(\"Two\", mesh = m)\n fail(\"after two nodes\")\n}", "late.killer").unwrap();
    let mut p = starter_project("t").unwrap();
    let mut h = History::default();
    run(&k, "stairs", &[("steps", num(2.0))], &mut h, &mut p).unwrap();
    let (snapshot, undo_len, state) = (p.clone(), h.undo_len(), h.state_id());
    let failures: Vec<Result<(), String>> = vec![
        run(&k, "late", &[], &mut h, &mut p),
        run(&k, "stairs", &[("steps", num(9999.0))], &mut h, &mut p),
        run(&k, "stairs", &[("nope", num(1.0))], &mut h, &mut p),
        run(&k, "stairs", &[("name", num(1.0))], &mut h, &mut p),
        run(&k, "does_not_exist", &[], &mut h, &mut p),
    ];
    for f in failures {
        assert!(f.is_err());
    }
    assert_eq!(p, snapshot);
    assert_eq!((h.undo_len(), h.state_id()), (undo_len, state));
}

const ENDLESS: &str =
    "command long \"Long\" {\n for i in range(0, 100000) {\n  for j in range(0, 1000) { let z = i + j }\n }\n}";

#[test]
fn cancel_and_timeout() {
    let mut k = KillerCommands::default();
    k.add_source(ENDLESS, "long.killer").unwrap();
    let mut p = starter_project("t").unwrap();
    let snapshot = p.clone();
    let mut h = History::default();
    let t = CancelToken::new();
    t.cancel();
    let e = k.run("long", &BTreeMap::new(), &mut h, &mut p, &t, Limits::default()).unwrap_err().0;
    assert!(e.contains("cancelled"), "{e}");
    // cancelled from another thread, mid-run
    let token = CancelToken::new();
    let (k2, p2, t2) = (k.clone(), p.clone(), token.clone());
    let worker = std::thread::spawn(move || {
        let started = Instant::now();
        let r = k2.plan("long", &BTreeMap::new(), &p2, &t2, Limits::default());
        (r.map(|_| ()).map_err(|e| e.0), started.elapsed())
    });
    std::thread::sleep(Duration::from_millis(30));
    let asked = Instant::now();
    token.cancel();
    let (r, total) = worker.join().unwrap();
    assert!(r.unwrap_err().contains("cancelled"));
    assert!(asked.elapsed() < Duration::from_millis(250), "stopped {:?} after cancel (run {total:?})", asked.elapsed());
    // timeout
    let limits = Limits { timeout: Duration::from_millis(50), ..Limits::default() };
    let start = Instant::now();
    let e = k.run("long", &BTreeMap::new(), &mut h, &mut p, &CancelToken::new(), limits).unwrap_err().0;
    assert!(e.contains("timed out") && start.elapsed() < Duration::from_secs(1), "{e}");
    // step limit
    let limits = Limits { max_steps: 10_000, ..Limits::default() };
    assert!(k
        .run("long", &BTreeMap::new(), &mut h, &mut p, &CancelToken::new(), limits)
        .unwrap_err()
        .0
        .contains("steps"));
    assert_eq!(p, snapshot);
    assert_eq!(h.undo_len(), 0);
}

#[test]
fn size_limit() {
    let k = KillerCommands::builtin();
    let mut p = starter_project("t").unwrap();
    let snapshot = p.clone();
    let mut h = History::default();
    let limits = Limits { max_vertices: 100, ..Limits::default() };
    let e = k.run("stairs", &BTreeMap::new(), &mut h, &mut p, &CancelToken::new(), limits).unwrap_err().0;
    assert!(e.contains("more than 100 vertices"), "{e}");
    assert_eq!(p, snapshot);
}

#[test]
fn two_commands_with_same_name_are_refused() {
    let mut k = KillerCommands::builtin();
    assert!(k.add_source("command stairs \"Again\" {\n}", "x.killer").unwrap_err().0.contains("already exists"));
}

// ---------------------------------------------------------------- benchmarks (B1-B4)
// cargo test -p studio-killer --release --test commands -- --ignored --nocapture

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

#[test]
#[ignore]
fn bench_command_execution() {
    let mut k = KillerCommands::default();
    k.add_source("command one \"One\" {\n node_add(\"N\")\n}", "one.killer").unwrap();
    k.add_source(ENDLESS, "long.killer").unwrap();
    let big = KillerCommands::builtin();
    let big_args = args(&[("steps", num(420.0)), ("rails", ParamValue::Bool(false))]);
    let none = BTreeMap::new();
    let ms = |s: Instant| s.elapsed().as_secs_f64() * 1e3;

    let (mut b1, mut b2, mut b3) = (vec![], vec![], vec![]);
    for _ in 0..30 {
        let mut p = starter_project("t").unwrap();
        let mut h = History::default();
        let s = Instant::now();
        k.run("one", &none, &mut h, &mut p, &CancelToken::new(), Limits::default()).unwrap();
        b1.push(ms(s));
        let s = Instant::now();
        let planned = big.plan("stairs", &big_args, &p, &CancelToken::new(), Limits::default()).unwrap();
        b2.push(ms(s));
        assert!(planned.vertices >= 10_000);
        let s = Instant::now();
        big.run("stairs", &big_args, &mut h, &mut p, &CancelToken::new(), Limits::default()).unwrap();
        h.undo(&mut p);
        b3.push(ms(s));
    }
    // B4
    let mut b4 = vec![];
    for _ in 0..10 {
        let p = starter_project("t").unwrap();
        let t = CancelToken::new();
        let (k2, t2) = (k.clone(), t.clone());
        let w = std::thread::spawn(move || k2.plan("long", &BTreeMap::new(), &p, &t2, Limits::default()).is_err());
        std::thread::sleep(Duration::from_millis(20));
        let s = Instant::now();
        t.cancel();
        assert!(w.join().unwrap());
        b4.push(ms(s));
    }
    // B5: loop iterations with a call each
    let mut k5 = KillerCommands::default();
    k5.add_source("command spin \"Spin\" {\n for i in range(0, 200000) { let z = sin(i) }\n}", "spin.killer").unwrap();
    let p = starter_project("t").unwrap();
    let s = Instant::now();
    let out = k5.plan("spin", &none, &p, &CancelToken::new(), Limits::default()).unwrap();
    let rate = out.steps as f64 / (ms(s) / 1e3);
    println!("B1 trivial command run+apply   median {:.3} ms (target <= 1)", median(b1));
    println!("B2 10080-vertex generator run  median {:.3} ms (target <= 50)", median(b2));
    println!("B3 same, run+convert+apply+undo median {:.3} ms (target <= 120)", median(b3));
    println!("B4 cancel latency              median {:.3} ms (target <= 100)", median(b4));
    println!("B5 interpreter steps/s {:.0} (information only)", rate);
}
