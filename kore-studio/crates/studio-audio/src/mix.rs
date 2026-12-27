//! The mix: every clip of every track at its place, on its bus.

use crate::{decode, resample, synth, AudioError, Pcm, Result, Samples};
use killer_core::audio::{is_file, AudioClip, GAIN};
use killer_core::timeline::Timeline;
use std::collections::HashMap;
use std::path::Path;

/// Which part of the film is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub fps: u32,
    /// First frame, and how many.
    pub first: u64,
    pub frames: u64,
    /// Frames of the whole film; loops without an end stop there.
    pub film: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mixed {
    pub rate: u32,
    /// Exactly as long as the frames, never outside -1 to 1.
    pub samples: Vec<[f32; 2]>,
    /// Loudest value before anything was cut off; above 1 it was too loud.
    pub peak: f64,
    /// Samples that were cut off.
    pub clipped: usize,
}

/// The sample at which a frame starts: `frame * rate / fps`, to the nearest one.
pub fn sample_of_frame(frame: u64, fps: u32, rate: u32) -> u64 {
    let fps = u128::from(fps.max(1));
    ((u128::from(frame) * u128::from(rate) * 2 + fps) / (2 * fps)) as u64
}

pub(crate) fn seconds_to_samples(seconds: f64, rate: u32) -> u64 {
    libm::round(seconds.max(0.0) * rate as f64) as u64
}

pub(crate) fn decibels(db: f32) -> f64 {
    if db <= *GAIN.start() {
        0.0
    } else {
        libm::pow(10.0, db as f64 / 20.0)
    }
}

/// The sample for a time on the timeline. Times are 32-bit numbers, which
/// cannot hold most frame times exactly; a time that means a frame gets the
/// sample of that frame, to the bit.
pub fn start_sample(seconds: f64, fps: u32, rate: u32) -> u64 {
    let frame = libm::round(seconds * fps as f64);
    // Rounding of the shot lengths and the start add up to about this much.
    let slack = 1e-6 + seconds * 2.0 * f32::EPSILON as f64;
    if frame >= 0.0 && (frame / fps as f64 - seconds).abs() <= slack {
        sample_of_frame(frame as u64, fps, rate)
    } else {
        seconds_to_samples(seconds, rate)
    }
}

/// Start of every shot of the film, in more precise numbers than the timeline
/// uses for pictures, because errors add up over many shots.
fn shot_starts(t: &Timeline) -> Vec<(&str, f64)> {
    let mut at = 0.0;
    let mut out = Vec::new();
    for (i, c) in t.cuts.iter().enumerate() {
        if i > 0 {
            at -= c.dissolve as f64;
        }
        out.push((c.shot.as_str(), at));
        at += t.shots.get(&c.shot).map_or(0.0, |s| s.seconds as f64);
    }
    out
}

/// Left and right factor. The middle leaves both as they are; to one side the
/// other gets quieter.
fn balance(pan: f32) -> [f64; 2] {
    let pan = pan as f64;
    [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)]
}

/// Mixes the sound of a film. Files are read below `folder`.
pub fn mix(t: &Timeline, folder: &Path, span: Span, rate: u32) -> Result<Mixed> {
    if span.fps == 0 || rate == 0 {
        return Err(AudioError::Invalid("the frame rate and the sample rate must be more than 0".into()));
    }
    let begin = sample_of_frame(span.first, span.fps, rate);
    let length = sample_of_frame(span.frames, span.fps, rate) as usize;
    let film_end = sample_of_frame(span.film, span.fps, rate).max(begin + length as u64);
    let mut sum = vec![[0.0f64; 2]; length];
    let mut sources: HashMap<&str, Pcm> = HashMap::new();
    let shots = shot_starts(t);
    for track in t.audio.tracks.values() {
        let bus = decibels(track.gain) * decibels(t.audio.mix.bus(track.bus)) * decibels(t.audio.mix.master);
        let side = balance(track.pan);
        for clip in &track.clips {
            if !sources.contains_key(clip.source.as_str()) {
                sources.insert(&clip.source, source(t, folder, &clip.source, rate)?);
            }
            let pcm = &sources[clip.source.as_str()];
            let own = balance(clip.pan);
            let gain = [0, 1].map(|c| bus * decibels(clip.gain) * side[c] * own[c]);
            let starts: Vec<f64> = match &clip.shot {
                None => vec![0.0],
                Some(name) => shots.iter().filter(|(n, _)| n == name).map(|(_, at)| *at).collect(),
            };
            for start in starts {
                let at = start_sample(start + clip.at as f64, span.fps, rate);
                add(&mut sum, begin, film_end, pcm, clip, gain, at);
            }
        }
    }
    let (mut peak, mut clipped) = (0.0f64, 0);
    let samples = sum
        .iter()
        .map(|s| {
            let loud = s[0].abs().max(s[1].abs());
            peak = peak.max(loud);
            clipped += usize::from(loud > 1.0);
            s.map(|v| v.clamp(-1.0, 1.0) as f32)
        })
        .collect();
    Ok(Mixed { rate, samples, peak, clipped })
}

fn source(t: &Timeline, folder: &Path, name: &str, rate: u32) -> Result<Pcm> {
    if is_file(name) {
        let pcm = decode::load(&folder.join(name))?;
        return Ok(resample(&pcm, rate).into_owned());
    }
    let sound = t.audio.sounds.get(name).ok_or_else(|| AudioError::Invalid(format!("there is no sound {name:?}")))?;
    let mono = synth::generate(sound, rate);
    Ok(Pcm { rate, samples: Samples::Float(mono.iter().map(|v| [*v; 2]).collect()) })
}

/// Adds one clip that starts at film sample `at` to the part from `begin` on.
fn add(sum: &mut [[f64; 2]], begin: u64, film_end: u64, pcm: &Pcm, clip: &AudioClip, gain: [f64; 2], at: u64) {
    let samples = |s: f32| seconds_to_samples(s as f64, pcm.rate);
    let (from, there) = (samples(clip.from), pcm.len() as u64);
    if there == 0 || (!clip.looped && from >= there) {
        return;
    }
    // How long it is heard: until its source, its own limit or the film ends.
    let mut length = if clip.looped { film_end.saturating_sub(at) } else { there - from };
    if let Some(s) = clip.seconds {
        length = length.min(samples(s));
    }
    let (fade_in, fade_out) = (samples(clip.fade_in), samples(clip.fade_out));
    let first = begin.saturating_sub(at);
    let last = length.min((begin + sum.len() as u64).saturating_sub(at));
    for k in first..last {
        let mut fade = 1.0;
        if k < fade_in {
            fade *= k as f64 / fade_in as f64;
        }
        let left = length - 1 - k;
        if left < fade_out {
            fade *= left as f64 / fade_out as f64;
        }
        let v = pcm.at(((from + k) % there) as usize);
        let o = &mut sum[(at + k - begin) as usize];
        o[0] += v[0] * gain[0] * fade;
        o[1] += v[1] * gain[1] * fade;
    }
}
