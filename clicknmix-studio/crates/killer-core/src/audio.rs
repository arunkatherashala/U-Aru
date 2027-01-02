//! Sound of a film: generated sounds, audio tracks and the mix.
//!
//! This is only the description (plain values, compared and saved like the rest
//! of the timeline). The crate `studio-audio` turns it into samples.

use std::collections::BTreeMap;

/// Quietest and loudest setting, in decibels. The quietest one is silence.
pub const GAIN: std::ops::RangeInclusive<f32> = -120.0..=24.0;
/// File types that can be played; a sound may not have such a name.
pub const FILE_TYPES: [&str; 6] = ["wav", "mp3", "ogg", "flac", "m4a", "mp4"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Square,
    Saw,
    Triangle,
}
pub const WAVES: [(&str, Wave); 4] =
    [("sine", Wave::Sine), ("square", Wave::Square), ("saw", Wave::Saw), ("triangle", Wave::Triangle)];

/// How the power of noise falls with its pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noise {
    White,
    Pink,
    Brown,
}
pub const NOISES: [(&str, Noise); 3] = [("white", Noise::White), ("pink", Noise::Pink), ("brown", Noise::Brown)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// The pitch moves evenly from `from` to `to` hertz.
    Tone { wave: Wave, from: f32, to: f32 },
    /// Only what lies between two pitches is let through; the upper one moves
    /// evenly from `below` to `below_to`. `None` leaves that side open.
    Noise { color: Noise, seed: u32, above: Option<f32>, below: Option<f32>, below_to: Option<f32> },
}

/// One tone or noise of a sound, with its loudness over time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub source: Source,
    /// Seconds after the start of the sound.
    pub at: f32,
    /// Until the end of the sound if not given.
    pub seconds: Option<f32>,
    /// Decibels.
    pub gain: f32,
    /// Seconds from silence to full, then to `sustain`; `release` ends the layer.
    pub attack: f32,
    pub decay: f32,
    /// Loudness between decay and release, 0 to 1.
    pub sustain: f32,
    pub release: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    pub seconds: f32,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bus {
    Music,
    #[default]
    Effects,
    Voice,
}
pub const BUSES: [(&str, Bus); 3] = [("music", Bus::Music), ("effects", Bus::Effects), ("voice", Bus::Voice)];

/// One sound or file placed on a track.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioClip {
    /// Name of a sound, or a file below the project folder (see [`is_file`]).
    pub source: String,
    /// The time counts from the start of this shot, each time the film shows
    /// it; without a shot it counts from the start of the film.
    pub shot: Option<String>,
    pub at: f32,
    /// Seconds left out at the start of the source.
    pub from: f32,
    /// Longest time it is heard.
    pub seconds: Option<f32>,
    pub looped: bool,
    /// Decibels.
    pub gain: f32,
    /// -1 is left, 1 is right.
    pub pan: f32,
    pub fade_in: f32,
    pub fade_out: f32,
}

impl AudioClip {
    pub fn new(source: impl Into<String>) -> Self {
        AudioClip {
            source: source.into(),
            shot: None,
            at: 0.0,
            from: 0.0,
            seconds: None,
            looped: false,
            gain: 0.0,
            pan: 0.0,
            fade_in: 0.0,
            fade_out: 0.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioTrack {
    pub bus: Bus,
    pub gain: f32,
    pub pan: f32,
    pub clips: Vec<AudioClip>,
}

/// Decibels of the three buses and of the whole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mix {
    pub music: f32,
    pub effects: f32,
    pub voice: f32,
    pub master: f32,
}

impl Mix {
    pub fn bus(&self, b: Bus) -> f32 {
        match b {
            Bus::Music => self.music,
            Bus::Effects => self.effects,
            Bus::Voice => self.voice,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audio {
    pub sounds: BTreeMap<String, Sound>,
    pub tracks: BTreeMap<String, AudioTrack>,
    pub mix: Mix,
}

/// Whether a source is a file: it then ends in one of [`FILE_TYPES`].
pub fn is_file(source: &str) -> bool {
    source.rsplit_once('.').is_some_and(|(_, e)| FILE_TYPES.iter().any(|t| e.eq_ignore_ascii_case(t)))
}

impl Audio {
    pub fn is_empty(&self) -> bool {
        *self == Audio::default()
    }

    /// How loud the soundtrack is at one moment, for pictures that
    /// react to sound: `[level, bass, mid, high]`, each 0 to 1.
    /// Generated sounds count exactly, from their layers' envelopes
    /// and pitches. A played file cannot be heard from its description,
    /// so it counts by its gains and fades alone, spread over the
    /// three bands; that part is an estimate and says so.
    /// `shot_start` gives the movie time a shot begins, for clips
    /// bound to a shot; a clip whose shot never plays is silent.
    pub fn levels_at(&self, seconds: f32, shot_start: impl Fn(&str) -> Option<f32>) -> [f32; 4] {
        let linear = |db: f32| if db <= -119.0 { 0.0 } else { 10f32.powf(db / 20.0) };
        let mut bands = [0.0f32; 3];
        for track in self.tracks.values() {
            for clip in &track.clips {
                let start = match &clip.shot {
                    Some(shot) => match shot_start(shot) {
                        Some(at) => at + clip.at,
                        None => continue,
                    },
                    None => clip.at,
                };
                let mut local = seconds - start;
                if local < 0.0 {
                    continue;
                }
                if let Some(longest) = clip.seconds {
                    if local >= longest {
                        continue;
                    }
                }
                let gain = linear(self.mix.master + self.mix.bus(track.bus) + track.gain + clip.gain);
                let fade = |t: f32, span: f32| if span > 0.0 { (t / span).clamp(0.0, 1.0) } else { 1.0 };
                let mut heard = gain * fade(local, clip.fade_in);
                if let Some(longest) = clip.seconds {
                    heard *= fade(longest - local, clip.fade_out);
                }
                if heard <= 0.0 {
                    continue;
                }
                match self.sounds.get(&clip.source) {
                    Some(sound) => {
                        local += clip.from;
                        if clip.looped && sound.seconds > 0.0 {
                            local %= sound.seconds;
                        }
                        if local >= sound.seconds {
                            continue;
                        }
                        for layer in &sound.layers {
                            let span = layer.seconds.unwrap_or(sound.seconds - layer.at);
                            let t = local - layer.at;
                            if t < 0.0 || t >= span {
                                continue;
                            }
                            // Attack, decay to sustain, release at the end.
                            let mut env = layer.sustain;
                            if t < layer.attack {
                                env = if layer.attack > 0.0 { t / layer.attack } else { 1.0 };
                            } else if t < layer.attack + layer.decay {
                                let k = if layer.decay > 0.0 { (t - layer.attack) / layer.decay } else { 1.0 };
                                env = 1.0 + (layer.sustain - 1.0) * k;
                            }
                            if layer.release > 0.0 {
                                env *= ((span - t) / layer.release).clamp(0.0, 1.0);
                            }
                            let pitch = match layer.source {
                                Source::Tone { from, to, .. } => {
                                    let k = if span > 0.0 { t / span } else { 0.0 };
                                    from + (to - from) * k
                                }
                                Source::Noise { above, below, below_to, .. } => {
                                    let top = match (below, below_to) {
                                        (Some(b), Some(b2)) => b + (b2 - b) * if span > 0.0 { t / span } else { 0.0 },
                                        (Some(b), None) => b,
                                        _ => 12_000.0,
                                    };
                                    ((above.unwrap_or(20.0).max(1.0)) * top.max(1.0)).sqrt()
                                }
                            };
                            let band = if pitch < 250.0 { 0 } else if pitch < 4_000.0 { 1 } else { 2 };
                            bands[band] += heard * linear(layer.gain) * env;
                        }
                    }
                    None => {
                        // A file (or a name nothing defines): gains and
                        // fades only, spread evenly. An estimate.
                        if is_file(&clip.source) {
                            for band in &mut bands {
                                *band += heard / 3.0;
                            }
                        }
                    }
                }
            }
        }
        let level = bands.iter().sum::<f32>().clamp(0.0, 1.0);
        [level, bands[0].clamp(0.0, 1.0), bands[1].clamp(0.0, 1.0), bands[2].clamp(0.0, 1.0)]
    }

    pub fn clips(&self) -> impl Iterator<Item = &AudioClip> {
        self.tracks.values().flat_map(|t| &t.clips)
    }

    /// Files that the tracks play, each once.
    pub fn files(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.clips().map(|c| c.source.as_str()).filter(|s| is_file(s)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The same sound after a shot got another name, or (`None`) was removed
    /// together with everything that plays in it.
    pub fn with_shot(&self, shot: &str, to: Option<&str>) -> Audio {
        let mut out = self.clone();
        for t in out.tracks.values_mut() {
            t.clips.retain(|c| to.is_some() || c.shot.as_deref() != Some(shot));
            for c in t.clips.iter_mut().filter(|c| c.shot.as_deref() == Some(shot)) {
                c.shot = to.map(String::from);
            }
        }
        out
    }

    /// Checks everything except whether shots exist.
    pub fn check(&self) -> Result<(), String> {
        for (name, s) in &self.sounds {
            check_sound(name, s).map_err(|e| format!("sound {name:?}: {e}"))?;
        }
        for (name, t) in &self.tracks {
            let all = check_level(t.gain, t.pan).and_then(|_| {
                t.clips.iter().try_for_each(|c| self.check_clip(c).map_err(|e| format!("play {:?}: {e}", c.source)))
            });
            all.map_err(|e| format!("audio {name:?}: {e}"))?;
        }
        let m = &self.mix;
        [m.music, m.effects, m.voice, m.master]
            .iter()
            .try_for_each(|g| check_level(*g, 0.0))
            .map_err(|e| format!("mix: {e}"))
    }

    pub fn check_clip(&self, c: &AudioClip) -> Result<(), String> {
        if is_file(&c.source) {
            check_path(&c.source)?;
        } else if !self.sounds.contains_key(&c.source) {
            return Err("there is no such sound".into());
        }
        check_level(c.gain, c.pan)?;
        times(&[c.at, c.from, c.fade_in, c.fade_out, c.seconds.unwrap_or(0.0)])
    }
}

/// Files stay inside the project folder, so that a project can be moved and a
/// script from someone else cannot read other files.
fn check_path(path: &str) -> Result<(), String> {
    let plain = !path.contains(['\\', ':', '\0'])
        && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..");
    if plain {
        Ok(())
    } else {
        Err("write the file as folder/name.wav, inside the folder of the project".into())
    }
}

pub fn check_level(gain: f32, pan: f32) -> Result<(), String> {
    if !GAIN.contains(&gain) {
        return Err(format!("gain is in decibels, {} to {}", GAIN.start(), GAIN.end()));
    }
    if !(-1.0..=1.0).contains(&pan) {
        return Err("pan must be within -1 (left) and 1 (right)".into());
    }
    Ok(())
}

fn times(all: &[f32]) -> Result<(), String> {
    if all.iter().all(|v| (0.0..=86_400.0).contains(v)) {
        Ok(())
    } else {
        Err("times must be 0 or more seconds, up to a day".into())
    }
}

fn check_sound(name: &str, s: &Sound) -> Result<(), String> {
    if is_file(name) {
        return Err("a sound cannot have the name of a file".into());
    }
    if !(s.seconds > 0.0 && s.seconds <= 600.0) {
        return Err("duration must be more than 0 and at most 600 seconds".into());
    }
    s.layers.iter().try_for_each(check_layer)
}

pub fn check_layer(l: &Layer) -> Result<(), String> {
    let pitch = |hz: f32| (1.0..=20_000.0).contains(&hz);
    let fine = match l.source {
        Source::Tone { from, to, .. } => pitch(from) && pitch(to),
        Source::Noise { above, below, below_to, .. } => {
            if below.is_none() && below_to.is_some() {
                return Err("'below_to' needs 'below'".into());
            }
            [above, below, below_to].into_iter().flatten().all(pitch)
        }
    };
    if !fine {
        return Err("a pitch must be 1 to 20000 hertz".into());
    }
    if !(0.0..=1.0).contains(&l.sustain) {
        return Err("sustain must be within 0 and 1".into());
    }
    check_level(l.gain, 0.0)?;
    times(&[l.at, l.attack, l.decay, l.release, l.seconds.unwrap_or(0.0)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film() -> Audio {
        let layer = |hz: f32| Layer {
            source: Source::Tone { wave: Wave::Sine, from: hz, to: hz },
            at: 0.0,
            seconds: None,
            gain: 0.0,
            attack: 0.1,
            decay: 0.0,
            sustain: 1.0,
            release: 0.1,
        };
        let mut a = Audio::default();
        a.sounds.insert("bass".into(), Sound { seconds: 1.0, layers: vec![layer(60.0)] });
        a.sounds.insert("bell".into(), Sound { seconds: 1.0, layers: vec![layer(6_000.0)] });
        let mut track = AudioTrack::default();
        track.clips.push(AudioClip { at: 2.0, ..AudioClip::new("bass") });
        track.clips.push(AudioClip { at: 2.0, shot: Some("B".into()), ..AudioClip::new("bell") });
        a.tracks.insert("main".into(), track);
        a
    }

    #[test]
    fn levels_follow_the_soundtrack() {
        let a = film();
        let shot = |s: &str| if s == "B" { Some(5.0) } else { None };
        // Silence before anything plays, and after it ends.
        assert_eq!(a.levels_at(1.0, shot), [0.0; 4]);
        assert_eq!(a.levels_at(3.5, shot), [0.0; 4]);
        // The bass note attacks, then holds: bass band only.
        let early = a.levels_at(2.05, shot);
        let held = a.levels_at(2.5, shot);
        assert!(early[0] > 0.0 && early[0] < held[0], "{early:?} {held:?}");
        assert!(held[1] > 0.9 && held[2] == 0.0 && held[3] == 0.0, "{held:?}");
        // The bell is bound to shot B, so it sounds at 5 + 2 seconds,
        // in the high band; without the shot it never sounds.
        let bell = a.levels_at(7.5, shot);
        assert!(bell[3] > 0.9 && bell[1] == 0.0, "{bell:?}");
        assert_eq!(a.levels_at(7.5, |_| None), [0.0; 4]);
        // Turning the master down turns the picture down with it.
        let mut quiet = film();
        quiet.mix.master = -20.0;
        let low = quiet.levels_at(2.5, shot);
        assert!(low[0] > 0.0 && low[0] < 0.2, "{low:?}");
    }
}
