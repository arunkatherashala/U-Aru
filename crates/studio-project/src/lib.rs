//! Project storage.
//!
//! A project is a directory:
//!
//! ```text
//! my-movie/
//!   project.kore            the project (scene, assets, settings)
//!   autosave/autosave.kore  newer unsaved work, removed by a normal save
//!   renders/                output of the renderer
//! ```
//!
//! [`ProjectStore`] is the seam for storage engines. [`ContainerStore`] is the
//! built-in one: a small versioned container, see `docs/PROJECT_FORMAT.md`.
//!
//! TODO(kore): add a `KoreStore` that implements [`ProjectStore`] with the real
//! KORE engine (`kore-store`), which also gives version history. Nothing outside
//! this crate depends on the container layout.

mod autosave;
mod container;

pub use autosave::Autosaver;
pub use container::{decode, encode, FORMAT_VERSION};

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use studio_core::Project;

#[derive(Debug)]
pub enum StoreError {
    Io(PathBuf, std::io::Error),
    /// The file is damaged or is not a project.
    Format(String),
    /// Written by a newer version of the studio.
    TooNew(u32),
    AlreadyExists(PathBuf),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Io(p, e) => write!(f, "{}: {e}", p.display()),
            StoreError::Format(m) => write!(f, "not a readable project file: {m}"),
            StoreError::TooNew(v) => {
                write!(f, "the project was saved by a newer studio (format {v}, this studio reads {FORMAT_VERSION})")
            }
            StoreError::AlreadyExists(p) => write!(f, "{} already holds a project", p.display()),
        }
    }
}

impl std::error::Error for StoreError {}

pub type Result<T> = std::result::Result<T, StoreError>;

/// A storage engine for project directories.
pub trait ProjectStore: Send + Sync {
    fn exists(&self, dir: &Path) -> bool;
    fn load(&self, dir: &Path) -> Result<Project>;
    /// Replaces the stored project. After a crash either the old or the new
    /// version is there, complete.
    fn save(&self, dir: &Path, project: &Project) -> Result<()>;
    fn save_autosave(&self, dir: &Path, project: &Project) -> Result<()>;
    /// Unsaved work left by a crash, if any.
    fn load_autosave(&self, dir: &Path) -> Result<Option<Project>>;
    fn clear_autosave(&self, dir: &Path) -> Result<()>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ContainerStore;

impl ContainerStore {
    pub fn project_file(dir: &Path) -> PathBuf {
        dir.join("project.kore")
    }
    pub fn autosave_file(dir: &Path) -> PathBuf {
        dir.join("autosave").join("autosave.kore")
    }
}

impl ProjectStore for ContainerStore {
    fn exists(&self, dir: &Path) -> bool {
        Self::project_file(dir).is_file()
    }
    fn load(&self, dir: &Path) -> Result<Project> {
        read(&Self::project_file(dir))
    }
    fn save(&self, dir: &Path, project: &Project) -> Result<()> {
        write_atomic(&Self::project_file(dir), &encode(project))
    }
    fn save_autosave(&self, dir: &Path, project: &Project) -> Result<()> {
        write_atomic(&Self::autosave_file(dir), &encode(project))
    }
    fn load_autosave(&self, dir: &Path) -> Result<Option<Project>> {
        let path = Self::autosave_file(dir);
        if path.is_file() {
            read(&path).map(Some)
        } else {
            Ok(None)
        }
    }
    fn clear_autosave(&self, dir: &Path) -> Result<()> {
        let path = Self::autosave_file(dir);
        match fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(StoreError::Io(path, e)),
            _ => Ok(()),
        }
    }
}

/// Creates a project directory; refuses to replace an existing project.
pub fn create(store: &dyn ProjectStore, dir: &Path, project: &Project) -> Result<()> {
    if store.exists(dir) {
        return Err(StoreError::AlreadyExists(dir.to_path_buf()));
    }
    store.save(dir, project)
}

/// Accepts a project directory or the `project.kore` inside it.
pub fn project_dir(path: &Path) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("kore")) {
        path.parent().map(Path::to_path_buf).unwrap_or_default()
    } else {
        path.to_path_buf()
    }
}

fn read(path: &Path) -> Result<Project> {
    let bytes = fs::read(path).map_err(|e| StoreError::Io(path.to_path_buf(), e))?;
    decode(&bytes)
}

/// Writes a sibling temporary file, flushes it to disk, then renames it over
/// the target, so a reader never sees a half-written file.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let io = |e| StoreError::Io(path.to_path_buf(), e);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io)?;
    }
    let tmp = path.with_extension("kore.tmp");
    let mut f = File::create(&tmp).map_err(io)?;
    f.write_all(bytes).and_then(|()| f.sync_all()).map_err(io)?;
    drop(f);
    // Virus scanners can hold the target open for a moment on Windows.
    let mut tries = 0;
    loop {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) if tries < 20 && e.kind() == std::io::ErrorKind::PermissionDenied => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10 * tries));
            }
            Err(e) => return Err(io(e)),
        }
    }
}
