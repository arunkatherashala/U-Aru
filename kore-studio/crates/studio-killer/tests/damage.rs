//! Damaged input never crashes or hangs the engine: it gives a film or a message.
//! The scripts are the real films with numbers swapped for bad ones and words
//! lost, doubled or exchanged. `DAMAGE_ROUNDS` runs more than the usual number.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

thread_local! {
    /// Where the last panic of this thread was.
    static PLACE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

const BAD: [&str; 12] =
    ["(0/0)", "(1/0)", "(0-1/0)", "0", "-1", "-0.0", "900000000000", "-900000000000", "0.0000001", "0.5", "3", "\"x\""];

/// Words, numbers, quoted texts and single signs.
fn pieces(s: &str) -> Vec<&str> {
    let (mut out, mut at) = (Vec::new(), 0);
    let b = s.as_bytes();
    while at < b.len() {
        let start = at;
        let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c >= 128;
        if b[at] == b'"' {
            at += 1;
            while at < b.len() && b[at] != b'"' && b[at] != b'\n' {
                at += 1;
            }
            at = (at + 1).min(b.len());
        } else if word(b[at]) {
            while at < b.len() && word(b[at]) {
                at += 1;
            }
        } else {
            at += 1;
        }
        out.push(&s[start..at]);
    }
    out
}

fn damaged(script: &str, d: &mut Dice) -> String {
    let mut p = pieces(script);
    let numbers: Vec<usize> = (0..p.len()).filter(|i| p[*i].starts_with(|c: char| c.is_ascii_digit())).collect();
    for _ in 0..1 + d.below(3) {
        let i = d.below(p.len());
        match d.below(16) {
            0 => p[i] = "",
            1 => p.insert(i, p[i]),
            2 => {
                let j = d.below(p.len());
                p.swap(i, j);
            }
            _ if !numbers.is_empty() => p[numbers[d.below(numbers.len())]] = BAD[d.below(BAD.len())],
            _ => {}
        }
    }
    p.concat()
}

fn message(e: Box<dyn std::any::Any + Send>) -> String {
    let text = e.downcast_ref::<String>().cloned();
    text.or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

/// Runs `work`, which tells whether the film plays, on damaged copies of all films; gives what went wrong, once each.
fn hunt(folders: &[&str], rounds: usize, work: fn(&str) -> bool) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut films: Vec<(String, String)> = Vec::new();
    for f in folders {
        for e in std::fs::read_dir(root.join(f)).unwrap().flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            if e.path().extension().is_some_and(|x| x == "killer") && !text.is_empty() && text.len() < 40_000 {
                films.push((e.file_name().to_string_lossy().into(), text));
            }
        }
    }
    films.sort();
    // Films that build very fine bodies take too long to damage many times.
    let slow = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for (name, text) in &films {
            let slow = &slow;
            scope.spawn(move || {
                let (tx, rx) = mpsc::channel();
                let text = text.clone();
                let run = move || drop(catch_unwind(AssertUnwindSafe(|| work(&text))).map(|_| tx.send(())));
                std::thread::Builder::new().stack_size(8 << 20).spawn(run).unwrap();
                if rx.recv_timeout(Duration::from_secs(4)).is_err() {
                    slow.lock().unwrap().push(name.clone());
                }
            });
        }
    });
    let slow = slow.into_inner().unwrap();
    films.retain(|f| !slow.contains(&f.0));
    assert!(films.len() >= 5, "only {} films are fast enough", films.len());
    let rounds = std::env::var("DAMAGE_ROUNDS").ok().and_then(|r| r.parse().ok()).unwrap_or(rounds);
    std::panic::set_hook(Box::new(|i| {
        PLACE.with(|p| p.replace(i.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default()));
    }));
    let found = Mutex::new(Vec::<String>::new());
    let (next, good) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            scope.spawn(|| loop {
                let r = next.fetch_add(1, Relaxed);
                if r >= rounds || found.lock().unwrap().len() >= 40 {
                    return;
                }
                let (name, text) = &films[r % films.len()];
                let bad = damaged(text, &mut Dice(0x9E37_79B9_7F4A_7C15 ^ (r as u64 * 7919)));
                let (tx, rx) = mpsc::channel();
                let job = bad.clone();
                let run = move || {
                    let done = catch_unwind(AssertUnwindSafe(|| work(&job)));
                    let at = PLACE.with(|p| p.take());
                    let _ = tx.send(done.map_err(|e| format!("{at} {}", message(e))));
                };
                std::thread::Builder::new().stack_size(8 << 20).spawn(run).unwrap();
                let line = match rx.recv_timeout(Duration::from_secs(40)) {
                    Ok(Ok(ok)) => {
                        good.fetch_add(ok.into(), Relaxed);
                        continue;
                    }
                    Ok(Err(line)) => line,
                    Err(_) => format!("does not end: {name}"),
                };
                let mut found = found.lock().unwrap();
                if !found.contains(&line) {
                    if let Ok(dir) = std::env::var("DAMAGE_KEEP") {
                        let _ = std::fs::write(format!("{dir}/case{}_{}", found.len(), name), &bad);
                    }
                    found.push(line);
                }
            });
        }
    });
    let _ = std::panic::take_hook();
    let (found, good) = (found.into_inner().unwrap(), good.into_inner());
    println!("{good} of {rounds} damaged films still play, {} faults", found.len());
    assert!(!found.is_empty() || good * 10 > rounds, "too few films get past the first lines: {good} of {rounds}");
    found
}

#[test]
fn damaged_films_never_crash() {
    let found = hunt(&["../../examples", "../../killer/rigs"], 600, |s| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let film = killer_vm::run_killer_script_in(s, &folder).is_ok();
        let Ok(p) = studio_killer::project_from_script(s) else { return film };
        for t in [0.0, 0.7] {
            let mut f = studio_killer::film::frame_at(&p, t).first;
            studio_rig::bend_meshes(&mut f);
        }
        // What the studio made, it can read again.
        killer_vm::run_killer_stage(&studio_killer::to_killer(&p)).expect("the text of the project is readable");
        true
    });
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn bad_numbers_and_ranges_are_explained() {
    let fails = |line: &str| match killer_vm::run_killer_script(&format!("let studio = ClickNMixStudio()\n{line}")) {
        Ok(_) => String::new(),
        Err(e) => e.0,
    };
    assert!(fails("let a = range()").contains("range(start, end)"));
    for bad in ["range(1/0)", "range(0/0)", "range(100000000000, 200000000000)", "range(0 - 100000000000, 5)"] {
        assert!(fails(&format!("let a = {bad}")).contains("range is limited"), "{bad}");
    }
}
