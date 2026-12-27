//! Background autosave.

use crate::{ProjectStore, Result};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use studio_core::Project;

/// Writes unsaved work every `interval`, on its own thread so that the
/// viewport does not stall on the disk.
pub struct Autosaver {
    store: Arc<dyn ProjectStore>,
    dir: PathBuf,
    interval: Duration,
    /// Content already on disk (history state id).
    written: Option<u64>,
    last: Instant,
    worker: Option<(u64, JoinHandle<Result<()>>)>,
}

impl Autosaver {
    pub fn new(store: Arc<dyn ProjectStore>, dir: PathBuf, interval: Duration) -> Self {
        Autosaver { store, dir, interval, written: None, last: Instant::now(), worker: None }
    }

    /// Call often (every frame). `state` identifies the content.
    pub fn tick(&mut self, project: &Project, state: u64, dirty: bool) {
        if self.worker.as_ref().is_some_and(|(_, w)| w.is_finished()) {
            self.wait();
        }
        if dirty && self.worker.is_none() && self.written != Some(state) && self.last.elapsed() >= self.interval {
            self.start(project, state);
        }
    }

    /// Writes now and waits; for shutdown with unsaved work.
    pub fn flush(&mut self, project: &Project, state: u64) {
        self.wait();
        if self.written != Some(state) {
            self.start(project, state);
            self.wait();
        }
    }

    /// The project was saved normally: drop the autosave.
    pub fn saved(&mut self) {
        // A write still running would bring the file back.
        self.wait();
        self.written = None;
        if let Err(e) = self.store.clear_autosave(&self.dir) {
            log::warn!("autosave: {e}");
        }
    }

    fn start(&mut self, project: &Project, state: u64) {
        // Meshes are shared, so this copy is small.
        let (store, dir, copy) = (self.store.clone(), self.dir.clone(), project.clone());
        self.worker = Some((state, std::thread::spawn(move || store.save_autosave(&dir, &copy))));
    }

    fn wait(&mut self) {
        let Some((state, worker)) = self.worker.take() else { return };
        self.last = Instant::now();
        match worker.join() {
            Ok(Ok(())) => {
                self.written = Some(state);
                log::info!("autosave written");
            }
            Ok(Err(e)) => log::error!("autosave failed: {e}"),
            Err(_) => log::error!("autosave thread panicked"),
        }
    }
}

impl Drop for Autosaver {
    fn drop(&mut self) {
        self.wait();
    }
}
