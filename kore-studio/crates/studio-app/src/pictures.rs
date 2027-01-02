//! Pictures as files: the moment at the playhead, and the posters of a project.

use std::path::Path;
use studio_core::animation::Frame;
use studio_core::Project;
use studio_killer::film;
use studio_render::{AdapterChoice, Offscreen};

fn write(r: &mut Offscreen, frames: &[Frame], size: (u32, u32), to: &Path) -> Result<(), String> {
    let png = r.render_frames(frames, size).and_then(|i| i.to_png()).map_err(|e| e.to_string())?;
    std::fs::write(to, png).map_err(|e| format!("{}: {e}", to.display()))
}

fn renderer() -> Result<Offscreen, String> {
    Offscreen::new(AdapterChoice::HighPerformance).map_err(|e| e.to_string())
}

/// The film at `time`, in the picture size of the project.
pub fn save_moment(p: &Project, time: f32, to: &Path) -> Result<(), String> {
    let s = p.settings();
    write(&mut renderer()?, &film::frames_at(p, time), (s.width, s.height), to)
}

/// The poster of one shot.
pub fn save_poster(p: &Project, shot: &str, to: &Path) -> Result<(), String> {
    let (frame, size) = film::still(p, shot).ok_or("this shot is not a poster")?;
    write(&mut renderer()?, &frame, size, to)
}

/// Every poster into a folder. How many there were.
pub fn save_posters(p: &Project, folder: &Path) -> Result<usize, String> {
    let all = film::stills(p);
    if all.is_empty() {
        return Err("No posters yet: open \"Poster\" on the Shot panel".into());
    }
    let mut r = renderer()?;
    for (shot, file) in &all {
        let (frame, size) = film::still(p, shot).ok_or("the shot is gone")?;
        write(&mut r, &frame, size, &folder.join(file))?;
    }
    Ok(all.len())
}
