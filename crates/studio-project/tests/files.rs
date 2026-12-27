//! Tests on real files.

use std::path::PathBuf;
use std::process::{Command as Process, Stdio};
use std::sync::Arc;
use std::time::Duration;
use studio_core::testkit::{heavy_project, random_project};
use studio_core::Project;
use studio_project::{create, Autosaver, ContainerStore, ProjectStore, StoreError};

struct TempDir(PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("kore-studio-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        TempDir(d)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn save_load_and_never_replace_by_create() {
    let d = TempDir::new("basic");
    let p = random_project(1);
    create(&ContainerStore, &d.0, &p).unwrap();
    assert_eq!(ContainerStore.load(&d.0).unwrap(), p);
    assert!(matches!(create(&ContainerStore, &d.0, &p), Err(StoreError::AlreadyExists(_))));
}

#[test]
fn autosave_appears_and_a_save_removes_it() {
    let d = TempDir::new("auto");
    let store = Arc::new(ContainerStore);
    let p = Project::starter("a");
    store.save(&d.0, &p).unwrap();
    let mut a = Autosaver::new(store.clone(), d.0.clone(), Duration::ZERO);
    a.tick(&p, 1, false);
    a.flush(&p, 0);
    assert_eq!(store.load_autosave(&d.0).unwrap(), Some(p.clone()));
    a.tick(&p, 2, true);
    a.saved();
    assert_eq!(store.load_autosave(&d.0).unwrap(), None);
}

#[test]
fn a7_only_kore_files_are_written() {
    let d = TempDir::new("nojson");
    ContainerStore.save(&d.0, &random_project(2)).unwrap();
    ContainerStore.save_autosave(&d.0, &random_project(2)).unwrap();
    let mut stack = vec![d.0.clone()];
    let mut files = 0;
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                assert_eq!(path.extension().unwrap(), "kore", "{path:?}");
                files += 1;
            }
        }
    }
    assert_eq!(files, 2);
}

const CHILD_DIR: &str = "KORE_STUDIO_CRASH_TEST_DIR";

/// Not a test by itself: the process that `a5_...` kills.
#[test]
#[ignore = "helper process of a5_killed_writer_never_leaves_a_broken_file"]
fn crash_writer_child() {
    let Some(dir) = std::env::var_os(CHILD_DIR).map(PathBuf::from) else { return };
    let versions = [heavy_project(3_000), heavy_project(9_000)];
    for i in 0.. {
        ContainerStore.save(&dir, &versions[i % 2]).unwrap();
        ContainerStore.save_autosave(&dir, &versions[(i + 1) % 2]).unwrap();
    }
}

#[test]
fn a5_killed_writer_never_leaves_a_broken_file() {
    let d = TempDir::new("crash");
    ContainerStore.save(&d.0, &heavy_project(3_000)).unwrap();
    let mut rewritten = 0;
    for round in 0..20u64 {
        let mut child = Process::new(std::env::current_exe().unwrap())
            .args(["--exact", "crash_writer_child", "--ignored"])
            .env(CHILD_DIR, &d.0)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(150 + round * 37 % 211));
        assert!(child.try_wait().unwrap().is_none(), "the writer must still run when it is killed");
        child.kill().unwrap();
        child.wait().unwrap();
        let main = ContainerStore.load(&d.0).unwrap_or_else(|e| panic!("round {round}: {e}"));
        let auto = ContainerStore.load_autosave(&d.0).unwrap_or_else(|e| panic!("round {round}: {e}"));
        rewritten += usize::from(auto.is_some() && main.name() == "heavy");
    }
    assert!(rewritten > 0, "the writer was killed before it ever wrote");
}
