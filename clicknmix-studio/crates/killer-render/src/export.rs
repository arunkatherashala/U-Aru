//! Direct MP4 export — mux the rendered `frame_%04d.png`
//! sequence plus the synthesized soundtrack into an H.264/AAC
//! MP4 through an `ffmpeg` subprocess. PNG frames and the WAV
//! are always kept; if ffmpeg is missing or fails, the caller
//! gets a clear error and the frames remain usable.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Export `frames_dir/frame_%04d.png` (+ optional WAV `audio`)
/// to `out` at `fps`, using `ffmpeg` from PATH.
pub fn export_mp4(frames_dir: &Path, fps: f32, audio: Option<&Path>,
                  out: &Path) -> Result<PathBuf, String>
{
    export_mp4_with_ffmpeg(Path::new("ffmpeg"), frames_dir, fps, audio, out)
}

/// Same as [`export_mp4`] with an explicit ffmpeg binary path
/// (also what the missing-ffmpeg test exercises).
pub fn export_mp4_with_ffmpeg(ffmpeg: &Path, frames_dir: &Path, fps: f32,
                              audio: Option<&Path>, out: &Path)
    -> Result<PathBuf, String>
{
    if !(fps > 0.0) || !fps.is_finite() {
        return Err(format!("MP4 export: invalid fps {fps}"));
    }
    let first = frames_dir.join("frame_0000.png");
    if !first.exists() {
        return Err(format!(
            "MP4 export: no frames found ({} missing); render the movie first",
            first.display()));
    }
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| {
                format!("MP4 export: cannot create {}: {e}", parent.display())
            })?;
        }
    }
    let pattern = frames_dir.join("frame_%04d.png");
    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-y")
        .args(["-framerate", &format!("{fps:.3}")])
        .arg("-i").arg(&pattern);
    if let Some(audio) = audio {
        if audio.exists() {
            cmd.arg("-i").arg(audio);
        }
    }
    // Even dimensions for yuv420p/H.264, faststart for web play.
    cmd.args(["-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2",
              "-c:v", "libx264", "-preset", "medium", "-crf", "18",
              "-pix_fmt", "yuv420p", "-r", &format!("{fps:.3}")]);
    if audio.map(|a| a.exists()).unwrap_or(false) {
        cmd.args(["-c:a", "aac", "-b:a", "160k"]);
    }
    cmd.args(["-movflags", "+faststart"]).arg(out);

    let output = cmd.output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("MP4 export: ffmpeg not found ({}). PNG frames and \
                     soundtrack.wav are kept — install ffmpeg and re-run \
                     with --mp4 to mux them.", ffmpeg.display())
        } else {
            format!("MP4 export: cannot run {}: {e}", ffmpeg.display())
        }
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = stderr.lines().rev().take(6).collect();
        return Err(format!(
            "MP4 export: ffmpeg failed ({}): {}",
            output.status,
            tail.into_iter().rev().collect::<Vec<_>>().join(" | ")));
    }
    if !out.exists() {
        return Err(format!(
            "MP4 export: ffmpeg reported success but {} is missing",
            out.display()));
    }
    Ok(out.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio, Frame};

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "killer-export-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_frames(dir: &Path, n: u32) {
        for i in 0..n {
            let mut f = Frame::new(64, 64);
            for (j, p) in f.pixels.iter_mut().enumerate() {
                *p = ((j + i as usize * 37) % 256) as u8;
            }
            f.write_png(&dir.join(format!("frame_{i:04}.png"))).unwrap();
        }
    }

    #[test]
    fn missing_ffmpeg_is_a_graceful_error() {
        let dir = temp_dir("noffmpeg");
        write_frames(&dir, 2);
        let err = export_mp4_with_ffmpeg(
            Path::new("/nonexistent/ffmpeg-xyz"), &dir, 30.0, None,
            &dir.join("movie.mp4")).unwrap_err();
        assert!(err.contains("ffmpeg not found"), "{err}");
        assert!(err.contains("kept"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_frames_is_a_clear_error() {
        let dir = temp_dir("noframes");
        let err = export_mp4(&dir, 30.0, None, &dir.join("movie.mp4"))
            .unwrap_err();
        assert!(err.contains("no frames"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_ffmpeg_muxes_frames_and_soundtrack() {
        if Command::new("ffmpeg").arg("-version").output()
            .map(|o| !o.status.success()).unwrap_or(true)
        {
            eprintln!("ffmpeg unavailable; skipping mux test");
            return;
        }
        let dir = temp_dir("mux");
        write_frames(&dir, 6);
        let wav = dir.join("soundtrack.wav");
        audio::write_soundtrack(&wav, 0.2, &[]).unwrap();
        let out = dir.join("movie.mp4");
        let made = export_mp4(&dir, 30.0, Some(&wav), &out).unwrap();
        assert_eq!(made, out);
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.len() > 1_000, "mp4 too small: {}", bytes.len());
        // ISO-BMFF brand box near the start of the file.
        assert!(bytes.windows(4).take(64).any(|w| w == b"ftyp"),
                "missing ftyp box");
        // Frames + soundtrack are kept alongside the MP4.
        assert!(dir.join("frame_0000.png").exists());
        assert!(wav.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
