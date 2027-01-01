//! Log file: plain text, one line per event, also on the error output.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

const MAX_BYTES: u64 = 1 << 20;

struct Logger {
    file: Mutex<File>,
    start: Instant,
}

impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        // The graphics crates report every resource at info level.
        m.level() <= log::Level::Warn || m.target().starts_with("studio") || m.target().starts_with("kore")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            let t = self.start.elapsed().as_secs_f32();
            let line = format!("{t:9.3} {:5} {}: {}\n", r.level(), r.target(), r.args());
            eprint!("{line}");
            if let Ok(mut f) = self.file.lock() {
                let _ = f.write_all(line.as_bytes());
            }
        }
    }
    fn flush(&self) {}
}

/// Starts logging to `<data>/logs/studio.log` and records panics there.
pub fn init(data: &Path) -> std::io::Result<PathBuf> {
    let path = data.join("logs").join("studio.log");
    std::fs::create_dir_all(data.join("logs"))?;
    let keep = std::fs::metadata(&path).is_ok_and(|m| m.len() < MAX_BYTES);
    let file = OpenOptions::new().create(true).write(true).append(keep).truncate(!keep).open(&path)?;
    if log::set_boxed_logger(Box::new(Logger { file: Mutex::new(file), start: Instant::now() })).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            log::error!("panic: {info}");
            default(info);
        }));
    }
    Ok(path)
}
