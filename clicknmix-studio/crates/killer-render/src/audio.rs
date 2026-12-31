//! Sound generation — a cheerful synthesized soundtrack written
//! by the engine itself (no audio assets, no dependencies).
//!
//! A bright C-major kids-pop loop (pentatonic melody, chord
//! arpeggio, bass, kick/hat/shaker) runs under the whole movie,
//! with effects timed to each segment/caption: a sparkle +
//! whoosh on every shot change, soft marimba blips following the
//! caption words, and clip-keyed effects (jump sweep, kick thump,
//! landing boom, spin swirl, dance claps, hero chord stab).
//! Output is 44.1 kHz stereo PCM16 WAV, deterministic for a given
//! timeline so renders are reproducible.

use std::path::Path;

pub const SAMPLE_RATE: u32 = 44_100;
pub const CHANNELS: u16 = 2;

/// One timeline segment the soundtrack should react to.
#[derive(Clone, Debug, Default)]
pub struct Cue {
    /// Segment start, seconds from movie start.
    pub start: f32,
    /// Segment length, seconds.
    pub seconds: f32,
    /// Clip name being performed (drives keyword effects).
    pub clip: String,
    /// Caption shown during the segment, if any.
    pub caption: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct SoundtrackInfo {
    pub duration_seconds: f32,
    pub sample_frames: usize,
    pub peak: f32,
    /// Hero voice lines mixed into the soundtrack (0 = music only).
    pub voice_lines: usize,
    /// Total seconds of voice placed inside the movie timeline.
    pub voice_seconds: f32,
}

/// One hero voice line to mix into the soundtrack at `start`
/// seconds. `samples` are mono PCM16 at `sample_rate` (any rate;
/// linearly resampled to 44.1 kHz). The music bed is ducked
/// (sidechain-style) while the line plays so speech stays clear.
#[derive(Clone, Debug)]
pub struct VoiceClip {
    pub start: f32,
    pub samples: Vec<i16>,
    pub sample_rate: u32,
    /// Linear gain applied after peak-normalising the clip.
    pub gain: f32,
    /// Stereo position -1 (left) .. 1 (right); 0 = centre.
    pub pan: f32,
}
impl VoiceClip {
    pub fn new(start: f32, samples: Vec<i16>, sample_rate: u32) -> Self {
        Self { start, samples, sample_rate, gain: 0.85, pan: 0.0 }
    }
    pub fn seconds(&self) -> f32 {
        if self.sample_rate == 0 { 0.0 }
        else { self.samples.len() as f32 / self.sample_rate as f32 }
    }
}

fn mtof(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

struct Mixer {
    buf: Vec<f32>, // interleaved stereo
    sr: f32,
    rng: u32,
}

impl Mixer {
    fn new(seconds: f32) -> Self {
        let frames = ((seconds * SAMPLE_RATE as f32).ceil() as usize).max(1);
        Self {
            buf: vec![0.0; frames * CHANNELS as usize],
            sr: SAMPLE_RATE as f32,
            rng: 0x9E37_79B9,
        }
    }
    fn frames(&self) -> usize {
        self.buf.len() / CHANNELS as usize
    }
    fn noise(&mut self) -> f32 {
        // Deterministic LCG white noise in [-1, 1).
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 9) as f32 / (1 << 23) as f32 - 1.0
    }
    fn add(&mut self, frame: usize, value: f32, pan: f32) {
        if frame >= self.frames() {
            return;
        }
        let l = (1.0 - pan.max(0.0)).sqrt();
        let r = (1.0 + pan.min(0.0)).sqrt();
        self.buf[frame * 2] += value * l;
        self.buf[frame * 2 + 1] += value * r;
    }
    /// Harmonic tone with exponential decay; freq may sweep
    /// freq0 -> freq1 (equal values = steady note).
    fn tone(&mut self, start: f32, dur: f32, freq0: f32, freq1: f32,
            amp: f32, pan: f32, harmonics: f32) {
        let s0 = (start * self.sr) as usize;
        let n = (dur * self.sr) as usize;
        let mut phase = 0.0f32;
        for i in 0..n {
            let t = i as f32 / self.sr;
            let frac = i as f32 / n.max(1) as f32;
            let freq = freq0 * (freq1 / freq0.max(1.0)).powf(frac);
            phase += std::f32::consts::TAU * freq / self.sr;
            let attack = (t / 0.008).min(1.0);
            let env = attack * (-3.0 * frac).exp();
            let v = phase.sin()
                + harmonics * (2.0 * phase).sin()
                + harmonics * 0.4 * (3.0 * phase).sin();
            self.add(s0 + i, amp * env * v / (1.0 + harmonics * 1.4), pan);
        }
    }
    /// Noise burst; `sweep` opens a one-pole lowpass over time
    /// (whoosh), otherwise plain hiss (hat/clap with fast decay).
    fn noise_burst(&mut self, start: f32, dur: f32, amp: f32, pan: f32,
                   sweep: bool) {
        let s0 = (start * self.sr) as usize;
        let n = (dur * self.sr) as usize;
        let mut lp = 0.0f32;
        for i in 0..n {
            let frac = i as f32 / n.max(1) as f32;
            let env = (frac * std::f32::consts::PI).sin().powi(2);
            let white = self.noise();
            let v = if sweep {
                let a = 0.02 + 0.5 * frac;
                lp += a * (white - lp);
                lp * 2.2
            } else {
                white * (1.0 - frac).powi(2)
            };
            self.add(s0 + i, amp * env * v, pan);
        }
    }
    fn kick(&mut self, start: f32, amp: f32) {
        self.tone(start, 0.14, 130.0, 48.0, amp, 0.0, 0.05);
    }
}

/// Synthesize the full soundtrack for a movie of `total_seconds`
/// with segment `cues`. Returns interleaved stereo PCM16 samples;
/// duration is `ceil(total * SAMPLE_RATE)` frames (minimum 0.1s
/// so even a degenerate timeline yields a valid, audible file).
pub fn synthesize_soundtrack(total_seconds: f32, cues: &[Cue]) -> Vec<i16> {
    synthesize_soundtrack_with_voices(total_seconds, cues, &[])
}

/// Like [`synthesize_soundtrack`], plus hero `voices` mixed in at
/// their timeline starts with the music ducked underneath them.
/// Lines starting past the end are dropped; a line running past
/// the end is truncated (the reviewer flags both from the plan).
pub fn synthesize_soundtrack_with_voices(
    total_seconds: f32, cues: &[Cue], voices: &[VoiceClip],
) -> Vec<i16> {
    let total = total_seconds.max(0.1);
    let mut buf = synthesize_music(total, cues);
    mix_voices(&mut buf, total, voices);
    finalize(buf)
}

fn synthesize_music(total: f32, cues: &[Cue]) -> Vec<f32> {
    let mut mix = Mixer::new(total);

    // --- music bed: 140 bpm, eighth-note grid -------------------
    let eighth = 60.0 / 140.0 / 2.0;
    let beat = eighth * 2.0;
    // C F G C | Am F G C (bass roots, MIDI)
    let roots = [48.0, 53.0, 55.0, 48.0, 57.0, 53.0, 55.0, 48.0];
    // Pentatonic melody, one bar of eighths (0 = rest).
    let melody = [72.0, 76.0, 79.0, 76.0, 81.0, 79.0, 76.0, 74.0,
                  72.0, 76.0, 79.0, 76.0, 74.0, 76.0, 72.0, 0.0];
    let mut bar = 0usize;
    let mut t = 0.0f32;
    while t < total {
        let root = roots[bar % roots.len()];
        for step in 0..8 {
            let st = t + step as f32 * eighth;
            if st >= total {
                break;
            }
            let note = melody[(bar % 2) * 8 + step];
            if note > 0.0 {
                let pan = if step % 2 == 0 { -0.15 } else { 0.15 };
                mix.tone(st, eighth * 1.7, mtof(note), mtof(note), 0.20, pan, 0.30);
            }
            if step % 2 == 0 {
                // Bass on beats, chord arpeggio sparkle above it.
                mix.tone(st, beat * 0.95, mtof(root), mtof(root), 0.17, 0.0, 0.15);
                mix.kick(st, 0.20);
                let chord = [0.0, 4.0, 7.0, 12.0][(step / 2) % 4];
                mix.tone(st, eighth * 1.2, mtof(root + 24.0 + chord),
                         mtof(root + 24.0 + chord), 0.05, 0.25, 0.2);
            } else {
                mix.noise_burst(st, 0.045, 0.05, if step % 4 == 1 { -0.3 } else { 0.3 }, false);
            }
        }
        t += beat * 4.0;
        bar += 1;
    }
    // Final tonic chime so the movie ends on a smile.
    if total > 0.6 {
        for (i, note) in [72.0, 76.0, 79.0, 84.0].iter().enumerate() {
            mix.tone(total - 0.55 + i as f32 * 0.09, 0.5,
                     mtof(*note), mtof(*note), 0.10, 0.0, 0.25);
        }
    }

    // --- segment / caption effects ------------------------------
    let penta = [72.0, 74.0, 76.0, 79.0, 81.0, 84.0];
    for (idx, cue) in cues.iter().enumerate() {
        if cue.start >= total {
            continue;
        }
        let pan = if idx % 2 == 0 { -0.35 } else { 0.35 };
        // Shot-change whoosh + sparkle arpeggio.
        mix.noise_burst(cue.start, 0.32, 0.07, pan, true);
        for k in 0..3 {
            let note = penta[(idx + k) % penta.len()];
            mix.tone(cue.start + k as f32 * 0.07, 0.28,
                     mtof(note), mtof(note), 0.09, pan, 0.35);
        }
        // Caption word blips: soft marimba following the words.
        if let Some(caption) = &cue.caption {
            let words = caption.split_whitespace().count().max(1);
            let span = cue.seconds.min(words as f32 * 0.22).max(0.2);
            for w in 0..words {
                let note = penta[(idx + w) % penta.len()] + 12.0;
                mix.tone(cue.start + 0.12 + span * w as f32 / words as f32,
                         0.16, mtof(note), mtof(note), 0.045, -pan, 0.15);
            }
        }
        // Clip-keyed effects.
        let clip = cue.clip.to_lowercase();
        if clip.contains("jump") {
            mix.tone(cue.start + 0.05, 0.34, 320.0, 940.0, 0.13, pan, 0.1);
        }
        if clip.contains("kick") {
            mix.noise_burst(cue.start + 0.12, 0.22, 0.10, pan, true);
            mix.tone(cue.start + 0.30, 0.22, 170.0, 42.0, 0.30, 0.0, 0.05);
        }
        if clip.contains("landing") || clip.contains("cape") {
            mix.tone(cue.start + 0.18, 0.55, 95.0, 36.0, 0.34, 0.0, 0.05);
            mix.noise_burst(cue.start + 0.18, 0.30, 0.08, 0.0, false);
        }
        if clip.contains("spin") {
            mix.tone(cue.start + 0.05, 0.45, 500.0, 1250.0, 0.09, -pan, 0.1);
            mix.tone(cue.start + 0.30, 0.35, 1250.0, 620.0, 0.09, pan, 0.1);
        }
        if clip.contains("dance") {
            let mut ct = cue.start + beat;
            while ct < (cue.start + cue.seconds).min(total) {
                mix.noise_burst(ct, 0.09, 0.11, 0.0, false);
                ct += beat * 2.0;
            }
        }
        if clip.contains("flex") || clip.contains("poster")
            || clip.contains("hero") || clip.contains("stance")
        {
            for note in [60.0, 64.0, 67.0] {
                mix.tone(cue.start + 0.04, 0.5, mtof(note), mtof(note),
                         0.07, pan, 0.45);
            }
        }
        if clip.contains("ninja") {
            mix.noise_burst(cue.start + 0.05, 0.18, 0.09, -pan, true);
            mix.noise_burst(cue.start + 0.35, 0.18, 0.09, pan, true);
        }
    }

    mix.buf
}

/// Duck the music under each voice line and add the (resampled,
/// peak-normalised) voice on top. Duck target 0.32 with ~30ms
/// attack / ~180ms release so the bed dips smoothly, not clicks.
fn mix_voices(buf: &mut [f32], total: f32, voices: &[VoiceClip]) {
    if voices.is_empty() { return; }
    let frames = buf.len() / CHANNELS as usize;
    let sr = SAMPLE_RATE as f32;
    // Duck envelope over the music.
    let mut duck = vec![1.0f32; frames];
    for v in voices {
        if v.start >= total || v.samples.is_empty() || v.sample_rate == 0 {
            continue;
        }
        let a = ((v.start - 0.05).max(0.0) * sr) as usize;
        let b = (((v.start + v.seconds() + 0.15).min(total)) * sr) as usize;
        for d in duck.iter_mut().take(b.min(frames)).skip(a) {
            *d = d.min(0.32);
        }
    }
    let (mut env, attack, release) = (1.0f32, 1.0 - (-1.0 / (0.03 * sr)).exp(),
                                      1.0 - (-1.0 / (0.18 * sr)).exp());
    for (f, target) in duck.iter().enumerate() {
        let k = if *target < env { attack } else { release };
        env += (target - env) * k;
        buf[f * 2] *= env;
        buf[f * 2 + 1] *= env;
    }
    // Voice samples on top.
    for v in voices {
        if v.start >= total || v.samples.is_empty() || v.sample_rate == 0 {
            continue;
        }
        let peak = v.samples.iter().map(|s| s.unsigned_abs() as f32)
            .fold(0.0, f32::max) / i16::MAX as f32;
        if peak < 0.001 { continue; }
        let norm = v.gain.clamp(0.0, 1.5) / peak;
        let (l, r) = ((1.0 - v.pan.clamp(-1.0, 1.0).max(0.0)).sqrt(),
                      (1.0 + v.pan.clamp(-1.0, 1.0).min(0.0)).sqrt());
        let start_frame = (v.start.max(0.0) * sr) as usize;
        let out_len = (v.seconds() * sr) as usize;
        for i in 0..out_len {
            let frame = start_frame + i;
            if frame >= frames { break; }
            // Linear resample from the clip's own rate.
            let pos = i as f32 * v.sample_rate as f32 / sr;
            let i0 = pos as usize;
            let frac = pos - i0 as f32;
            let a = v.samples[i0.min(v.samples.len() - 1)] as f32;
            let b = v.samples[(i0 + 1).min(v.samples.len() - 1)] as f32;
            let s = (a + (b - a) * frac) / i16::MAX as f32 * norm;
            buf[frame * 2] += s * l;
            buf[frame * 2 + 1] += s * r;
        }
    }
}

/// Fade, soft-clip, normalize, quantize the interleaved stereo mix.
fn finalize(mut buf: Vec<f32>) -> Vec<i16> {
    let frames = buf.len() / CHANNELS as usize;
    let fade = (0.05 * SAMPLE_RATE as f32) as usize;
    let mut peak = 0.0f32;
    for (i, s) in buf.iter_mut().enumerate() {
        let frame = i / CHANNELS as usize;
        let g = if frame < fade {
            frame as f32 / fade.max(1) as f32
        } else if frame + fade >= frames {
            (frames - frame) as f32 / fade.max(1) as f32
        } else {
            1.0
        };
        *s = (*s * g).tanh();
        peak = peak.max(s.abs());
    }
    let gain = if peak > 0.01 { 0.89 / peak } else { 1.0 };
    buf.iter()
        .map(|s| (s * gain * i16::MAX as f32).clamp(-32768.0, 32767.0) as i16)
        .collect()
}

/// Encode interleaved PCM16 samples as a complete WAV file
/// (canonical 44-byte RIFF header, no extra chunks).
pub fn wav_bytes(samples: &[i16], sample_rate: u32, channels: u16) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let byte_rate = sample_rate * channels as u32 * 2;
    let block_align = channels * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Synthesize and write `soundtrack.wav`-style file at `path`
/// (parent directories are created).
pub fn write_soundtrack(path: &Path, total_seconds: f32, cues: &[Cue])
    -> std::io::Result<SoundtrackInfo>
{
    write_soundtrack_with_voices(path, total_seconds, cues, &[])
}

/// [`write_soundtrack`] plus hero voices mixed in (see
/// [`synthesize_soundtrack_with_voices`]).
pub fn write_soundtrack_with_voices(
    path: &Path, total_seconds: f32, cues: &[Cue], voices: &[VoiceClip],
) -> std::io::Result<SoundtrackInfo>
{
    let samples = synthesize_soundtrack_with_voices(total_seconds, cues, voices);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, wav_bytes(&samples, SAMPLE_RATE, CHANNELS))?;
    let peak = samples.iter().map(|s| s.unsigned_abs() as f32)
        .fold(0.0, f32::max) / i16::MAX as f32;
    let placed: Vec<&VoiceClip> = voices.iter()
        .filter(|v| v.start < total_seconds.max(0.1) && !v.samples.is_empty())
        .collect();
    Ok(SoundtrackInfo {
        duration_seconds: samples.len() as f32
            / CHANNELS as f32 / SAMPLE_RATE as f32,
        sample_frames: samples.len() / CHANNELS as usize,
        peak,
        voice_lines: placed.len(),
        voice_seconds: placed.iter()
            .map(|v| v.seconds().min(total_seconds.max(0.1) - v.start.max(0.0)))
            .sum(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cues() -> Vec<Cue> {
        vec![
            Cue { start: 0.0, seconds: 1.6, clip: "poster".into(),
                  caption: Some("Grapes Hero! Yummy yummy!".into()) },
            Cue { start: 1.6, seconds: 1.2, clip: "ninja_kick".into(),
                  caption: Some("Flying kick!".into()) },
            Cue { start: 2.8, seconds: 1.4, clip: "superhero_landing".into(),
                  caption: Some("Superhero landing!".into()) },
        ]
    }

    #[test]
    fn wav_header_and_duration() {
        let samples = synthesize_soundtrack(4.2, &cues());
        assert_eq!(samples.len(), (4.2f32 * SAMPLE_RATE as f32).ceil() as usize * 2);
        let wav = wav_bytes(&samples, SAMPLE_RATE, CHANNELS);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u16::from_le_bytes([wav[20], wav[21]]), 1, "PCM");
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), CHANNELS);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), SAMPLE_RATE);
        assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 16, "PCM16");
        assert_eq!(&wav[36..40], b"data");
        let data_len = u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize;
        assert_eq!(data_len, samples.len() * 2);
        assert_eq!(wav.len(), 44 + data_len);
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize,
                   wav.len() - 8);
    }

    #[test]
    fn soundtrack_is_audible_not_silent() {
        let samples = synthesize_soundtrack(4.2, &cues());
        let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(peak > 20_000, "peak {peak} should be near full scale");
        let rms = (samples.iter().map(|s| (*s as f64).powi(2)).sum::<f64>()
            / samples.len() as f64).sqrt();
        assert!(rms > 1_500.0, "RMS {rms:.0} too quiet");
        // No long silent hole: every 0.25s window has energy.
        let win = SAMPLE_RATE as usize / 4 * 2;
        for chunk in samples.chunks(win) {
            let e: i64 = chunk.iter().map(|s| (*s as i64).abs()).sum();
            assert!(e > 10_000, "silent window");
        }
    }

    #[test]
    fn cues_change_the_audio_and_synth_is_deterministic() {
        let with = synthesize_soundtrack(4.2, &cues());
        let without = synthesize_soundtrack(4.2, &[]);
        assert_ne!(with, without, "segment effects must be audible");
        assert_eq!(with, synthesize_soundtrack(4.2, &cues()),
                   "same timeline -> same soundtrack");
        // Kick thump region (cue 2 + 0.3s) carries extra energy.
        let energy = |s: &[i16], from: f32, to: f32| -> i64 {
            let a = (from * SAMPLE_RATE as f32) as usize * 2;
            let b = (to * SAMPLE_RATE as f32) as usize * 2;
            s[a.min(s.len())..b.min(s.len())]
                .iter().map(|v| (*v as i64).abs()).sum()
        };
        assert!(energy(&with, 1.85, 2.15) > energy(&without, 1.85, 2.15));
    }

    #[test]
    fn degenerate_duration_still_valid() {
        let samples = synthesize_soundtrack(0.0, &[]);
        assert_eq!(samples.len(),
                   (0.1f32 * SAMPLE_RATE as f32).ceil() as usize * 2);
        assert!(samples.iter().any(|s| *s != 0));
    }
    #[test]
    fn voices_mix_in_duck_music_and_resample() {
        // 0.5s of 22050 Hz voice at t=1.0 in a 3s movie.
        let voice: Vec<i16> = (0..11025)
            .map(|i| ((i as f32 * 0.11).sin() * 9000.0) as i16).collect();
        let clip = VoiceClip::new(1.0, voice, 22050);
        assert!((clip.seconds() - 0.5).abs() < 0.01);
        let plain = synthesize_soundtrack(3.0, &[]);
        let mixed = synthesize_soundtrack_with_voices(3.0, &[], &[clip]);
        assert_eq!(plain.len(), mixed.len(), "duration unchanged");
        assert_ne!(plain, mixed, "voice must change the soundtrack");
        let energy = |s: &[i16], from: f32, to: f32| -> i64 {
            let a = (from * SAMPLE_RATE as f32) as usize * 2;
            let b = (to * SAMPLE_RATE as f32) as usize * 2;
            s[a..b].iter().map(|v| (*v as i64).abs()).sum()
        };
        // Voice window differs strongly; pre-voice window is the
        // same music (only global normalisation may scale it).
        assert!(energy(&mixed, 1.05, 1.45) != energy(&plain, 1.05, 1.45));
        // Peak stays controlled (no clipping blow-up).
        let peak = mixed.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(peak <= 32767 && peak > 15000, "peak {peak}");
        // Deterministic.
        let clip2 = VoiceClip::new(1.0, (0..11025)
            .map(|i| ((i as f32 * 0.11).sin() * 9000.0) as i16).collect(), 22050);
        assert_eq!(mixed, synthesize_soundtrack_with_voices(3.0, &[], &[clip2]));
        // Line past the end is dropped, not a panic / longer file.
        let late = VoiceClip::new(9.0, vec![8000; 4410], 44100);
        assert_eq!(synthesize_soundtrack_with_voices(3.0, &[], &[late]).len(),
                   plain.len());
    }
}
