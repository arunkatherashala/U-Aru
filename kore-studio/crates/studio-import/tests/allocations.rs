//! Posing a frame must not ask the memory allocator more often than it did
//! before captions and effects of shots were added. Alone in its own program:
//! the counter sees every thread.

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use studio_core::{animation, Project};
use studio_import::killer::KillerScene;
use studio_killer::film;

struct Counting;
static CALLS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: hands every call on to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        CALLS.fetch_add(1, Ordering::Relaxed);
        System.realloc(p, l, n)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Recorded before the change, for all 300 frames of the battle film.
const POSE: usize = 155_700;
const WITH_EFFECTS: usize = 1_677_071;

#[test]
fn d9_posing_a_frame_allocates_no_more_than_before() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fruit_wars_battle10s.killer");
    // The film as it was recorded: its posters were not in the project then.
    let text = std::fs::read_to_string(&file).unwrap();
    let film: Vec<&str> = text.lines().filter(|l| !l.contains("_poster(")).collect();
    assert_eq!(film.len() + 3, text.lines().count());
    let plan = killer_vm::run_killer_script_in(&film.join("\n"), file.parent().unwrap()).unwrap();
    let mut p = Project::new("battle");
    KillerScene::from(plan).import_movie(&p).unwrap().command.apply(&mut p).unwrap();
    let count = |frame: &dyn Fn(f32)| {
        let all = || (0..300).for_each(|i| frame(i as f32 / 30.0));
        all(); // fills the stores of simulations
        let before = CALLS.load(Ordering::Relaxed);
        all();
        CALLS.load(Ordering::Relaxed) - before
    };
    let pose = count(&|t| drop(std::hint::black_box(animation::frame_at(&p, t))));
    let effects = count(&|t| drop(std::hint::black_box(film::frame_at(&p, t))));
    println!("pose {pose}, with effects {effects}");
    // 2 %: the test harness has threads of its own.
    assert!(pose <= POSE + POSE / 50, "pose: {pose} calls, before {POSE}");
    assert!(effects <= WITH_EFFECTS + WITH_EFFECTS / 50, "with effects: {effects} calls, before {WITH_EFFECTS}");
}
