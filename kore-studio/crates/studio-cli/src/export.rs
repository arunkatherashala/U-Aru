//! A film with its sound in one file.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use studio_audio::{mix, sample_of_frame, to_i16, write_wav, Mixed, Span};
use studio_core::audio::{Audio, AudioClip, AudioTrack};
use studio_core::{animation, Project};
use studio_killer::film;
use studio_media::avi::AviWriter;
use studio_media::mp4::{AudioSettings, Mp4Writer};
use studio_render::{Image, Offscreen};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// H.264 and AAC.
    Mp4,
    /// Motion-JPEG and PCM.
    Avi,
    /// Only the sound.
    Wav,
}

impl Format {
    pub fn named(name: &str) -> Option<Format> {
        match name.to_ascii_lowercase().as_str() {
            "mp4" => Some(Format::Mp4),
            "avi" => Some(Format::Avi),
            "wav" => Some(Format::Wav),
            _ => None,
        }
    }
}

/// Where the sound comes from.
pub enum Sound {
    /// The `audio` blocks of the film; files are below this folder.
    Film(PathBuf),
    /// This file, from the start of the film, instead of them.
    File(PathBuf),
    None,
}

pub struct Settings {
    pub format: Format,
    pub sound: Sound,
    pub size: (u32, u32),
    pub fps: u32,
    /// First frame, and how many (all that are left if not given).
    pub first: u64,
    pub frames: Option<u64>,
    /// 1 to 100.
    pub quality: u8,
    /// Samples per second.
    pub rate: u32,
}

/// What was written, and how long each part of the work took.
pub struct Summary {
    pub frames: u64,
    pub sound: Option<Mixed>,
    pub bytes: u64,
    pub mix: Duration,
    pub render: Duration,
    pub encode: Duration,
}

/// Writes under another name first, so that a failed export leaves nothing behind.
struct Unfinished {
    part: PathBuf,
    kept: bool,
}

impl Unfinished {
    fn new(to: &Path) -> Self {
        let mut name = to.as_os_str().to_owned();
        name.push(".part");
        Unfinished { part: name.into(), kept: false }
    }
    fn keep(mut self, to: &Path) -> Result<()> {
        std::fs::rename(&self.part, to).map_err(|e| format!("{}: {e}", to.display()))?;
        self.kept = true;
        Ok(())
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if !self.kept {
            let _ = std::fs::remove_file(&self.part);
        }
    }
}

enum Writer {
    Mp4(Box<Mp4Writer<std::io::BufWriter<std::fs::File>>>),
    Avi(AviWriter<std::io::BufWriter<std::fs::File>>),
}

impl Writer {
    fn push(&mut self, image: &Image, sound: &[[f32; 2]]) -> Result<()> {
        match self {
            Writer::Mp4(w) => w.push(image, sound)?,
            Writer::Avi(w) => {
                w.push_sound(&to_i16(sound))?;
                w.push(image)?;
            }
        }
        Ok(())
    }
}

fn film_sound(p: &Project, s: &Settings, span: Span) -> Result<Option<Mixed>> {
    let mixed = match &s.sound {
        Sound::None => return Ok(None),
        Sound::Film(_) if p.timeline().audio.tracks.is_empty() => return Ok(None),
        Sound::Film(folder) => mix(p.timeline(), folder, span, s.rate)?,
        Sound::File(file) => {
            let name = file.file_name().ok_or("--audio needs a file")?.to_string_lossy().into_owned();
            if !studio_core::audio::is_file(&name) {
                let known = studio_core::audio::FILE_TYPES.join(", ");
                return Err(format!("--audio {}: known sound files are {known}", file.display()).into());
            }
            let mut t = p.timeline().clone();
            let track = AudioTrack { clips: vec![AudioClip::new(name)], ..AudioTrack::default() };
            t.audio = Audio { tracks: [("Sound".to_string(), track)].into(), ..Audio::default() };
            mix(&t, file.parent().unwrap_or(Path::new("")), span, s.rate)?
        }
    };
    Ok(Some(mixed))
}

/// Renders and writes the film. `renderer` is only asked for if there are pictures.
pub fn export(p: &Project, to: &Path, s: &Settings, renderer: impl FnOnce() -> Result<Offscreen>) -> Result<Summary> {
    if s.fps == 0 {
        return Err("--fps must be more than 0".into());
    }
    let film = (f64::from(animation::film_seconds(p)) * f64::from(s.fps)).round().max(1.0) as u64;
    let frames = s.frames.unwrap_or(film.saturating_sub(s.first));
    if frames == 0 {
        return Err(format!("nothing to export: the film has {film} frames").into());
    }
    let start = Instant::now();
    let sound = film_sound(p, s, Span { fps: s.fps, first: s.first, frames, film })?;
    let mut out =
        Summary { frames, sound, bytes: 0, mix: start.elapsed(), render: Duration::ZERO, encode: Duration::ZERO };
    let unfinished = Unfinished::new(to);
    let rate = out.sound.as_ref().map(|m| m.rate);
    let pcm: &[[f32; 2]] = out.sound.as_ref().map_or(&[], |m| &m.samples);
    let writer = match s.format {
        Format::Wav => {
            let rate = rate.ok_or("the film has no sound; give it an audio block or use --audio FILE")?;
            write_wav(&unfinished.part, rate, &to_i16(pcm))?;
            None
        }
        Format::Mp4 => {
            let audio = rate.map(AudioSettings::new);
            Some(Writer::Mp4(Box::new(Mp4Writer::create(&unfinished.part, s.size, s.fps, s.quality, audio)?)))
        }
        Format::Avi => Some(Writer::Avi(AviWriter::create(&unfinished.part, s.size, s.fps, s.quality, rate)?)),
    };
    if let Some(mut writer) = writer {
        let mut renderer = renderer()?;
        let at = |frame: u64| rate.map_or(0, |r| sample_of_frame(frame, s.fps, r) as usize);
        for i in 0..frames {
            let start = Instant::now();
            let frame = film::frames_at(p, (s.first + i) as f32 / s.fps as f32);
            let image = renderer.render_frames(&frame, s.size)?;
            let drawn = Instant::now();
            writer.push(&image, &pcm[at(i)..at(i + 1)])?;
            out.render += drawn - start;
            out.encode += drawn.elapsed();
        }
        let start = Instant::now();
        match writer {
            Writer::Mp4(w) => drop(w.finish()?),
            Writer::Avi(w) => drop(w.finish()?),
        }
        out.encode += start.elapsed();
    }
    out.bytes = std::fs::metadata(&unfinished.part)?.len();
    unfinished.keep(to)?;
    Ok(out)
}
