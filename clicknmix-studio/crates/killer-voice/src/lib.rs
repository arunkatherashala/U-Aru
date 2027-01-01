//! Killer Voice — Phase 0 prototype (see docs/KILLER_VOICE_AGENTS.md).
//!
//! Two deterministic, offline, zero-dependency pieces:
//! 1. [`parse_command`]: voice-command grammar for K-Studio
//!    ("banana dance cheyyi", "camera zoom in", "render cheyyi").
//!    English + Roman Telugu keywords. This is the layer that must
//!    work with no network and no LLM — instant and unit-tested.
//! 2. [`synthesize_wav`]: a simple formant speech synth writing
//!    PCM16 WAV. Honest limit: robotic vowel-ish voice, an offline
//!    fallback — not neural TTS, not a singer.

/// A parsed studio voice command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceCommand {
    /// Play a clip on a hero: "banana dance", "melon flex cheyyi".
    Play { hero: String, clip: String },
    /// Camera move: "camera zoom in", "orbit left".
    Camera { move_name: String },
    /// "render cheyyi" / "movie render".
    Render,
    /// "review cheyyi" / "score cheppu".
    Review,
    /// "aapu" / "stop".
    Stop,
    /// Not a known command — hand to the LLM brain (Phase 3).
    Unknown(String),
}

const HEROES: &[(&str, &str)] = &[
    ("banana", "BananaNinja"),
    ("melon", "WatermelonFighter"),
    ("watermelon", "WatermelonFighter"),
    ("strawberry", "StrawberryHero"),
    ("grapes", "GrapesHero"),
    ("grape", "GrapesHero"),
    ("mango", "Mango"),
    ("apple", "Apple"),
    ("orange", "Orange"),
];

const CLIPS: &[&str] = &[
    "dance", "jump", "flex", "spin", "kick", "ninja kick", "ninja stance",
    "cape landing", "thumbs up", "wave", "run", "clap", "bow", "idle",
    "flying kick", "backflip", "superhero landing",
];

const CAMERA_MOVES: &[(&str, &str)] = &[
    ("zoom in", "zoom_in"),
    ("zoom out", "zoom_out"),
    ("orbit left", "orbit_left"),
    ("orbit right", "orbit_right"),
    ("pan left", "pan_left"),
    ("pan right", "pan_right"),
    ("close up", "close_up"),
    ("closeup", "close_up"),
];

/// Parse one spoken utterance (already transcribed by STT, or typed)
/// into a studio command. Case-insensitive; filler words like
/// "mama", "please", "cheyyi", "cheyu" are ignored.
pub fn parse_command(text: &str) -> VoiceCommand {
    let lower = text.to_lowercase();
    let clean: String = lower
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect();
    let words: Vec<&str> = clean.split_whitespace().collect();
    let joined = words.join(" ");

    if words.iter().any(|w| matches!(*w, "stop" | "aapu" | "apu" | "cancel")) {
        return VoiceCommand::Stop;
    }
    if words.iter().any(|w| matches!(*w, "render" | "export")) {
        return VoiceCommand::Render;
    }
    if words.iter().any(|w| matches!(*w, "review" | "score" | "check")) {
        return VoiceCommand::Review;
    }
    for (phrase, name) in CAMERA_MOVES {
        if joined.contains(phrase) {
            return VoiceCommand::Camera { move_name: name.to_string() };
        }
    }
    // Hero + clip, either order: "banana dance" / "dance banana".
    let hero = HEROES.iter().find(|(k, _)| words.contains(k)).map(|(_, v)| *v);
    let clip = CLIPS.iter().copied()
        .filter(|c| joined.contains(c))
        .max_by_key(|c| c.len());
    if let (Some(hero), Some(clip)) = (hero, clip) {
        return VoiceCommand::Play {
            hero: hero.to_string(),
            clip: clip.replace(' ', "_"),
        };
    }
    VoiceCommand::Unknown(text.trim().to_string())
}

/// Voice profile: pitch/energy per hero (Phase 0 formant synth knobs).
#[derive(Clone, Copy, Debug)]
pub struct VoiceProfile {
    pub base_hz: f64,
    pub energy: f64,
}

impl VoiceProfile {
    /// Clamp authored values into the range the synth can
    /// actually voice. A NaN/negative pitch or energy from a
    /// script used to produce silent or garbage PCM with no
    /// error; now it falls back to neutral pitch / bounded
    /// energy instead.
    pub fn sanitized(self) -> Self {
        Self {
            base_hz: if self.base_hz.is_finite() {
                self.base_hz.clamp(50.0, 400.0)
            } else { 150.0 },
            energy: if self.energy.is_finite() {
                self.energy.clamp(0.0, 2.0)
            } else { 1.0 },
        }
    }
    pub fn hero() -> Self { Self { base_hz: 110.0, energy: 1.25 } }   // Melon
    pub fn ninja() -> Self { Self { base_hz: 165.0, energy: 1.1 } }   // Banana
    pub fn bright() -> Self { Self { base_hz: 220.0, energy: 1.15 } } // Strawberry
    pub fn cool() -> Self { Self { base_hz: 140.0, energy: 0.9 } }    // Grapes
    pub fn neutral() -> Self { Self { base_hz: 150.0, energy: 1.0 } }
}

impl VoiceCommand {
    /// Canonical one-line action, e.g. "play:BananaNinja:dance",
    /// "camera:zoom_in", "render". Killer scripts / MoviePlan
    /// record this so a spoken command is auditable after parsing.
    pub fn action(&self) -> String {
        match self {
            VoiceCommand::Play { hero, clip } => format!("play:{hero}:{clip}"),
            VoiceCommand::Camera { move_name } => format!("camera:{move_name}"),
            VoiceCommand::Render => "render".into(),
            VoiceCommand::Review => "review".into(),
            VoiceCommand::Stop => "stop".into(),
            VoiceCommand::Unknown(t) => format!("unknown:{t}"),
        }
    }
}

/// Per-hero voice: (profile name, profile). Name matching is
/// case-insensitive substring, so both script names
/// ("WatermelonFighter") and spoken names ("melon") resolve.
pub fn hero_voice(hero: &str) -> (&'static str, VoiceProfile) {
    let h = hero.to_lowercase();
    if h.contains("banana") {
        ("ninja", VoiceProfile::ninja())
    } else if h.contains("watermelon") || h.contains("melon") {
        ("hero", VoiceProfile::hero())
    } else if h.contains("strawberry") {
        ("bright", VoiceProfile::bright())
    } else if h.contains("grape") {
        ("cool", VoiceProfile::cool())
    } else {
        ("neutral", VoiceProfile::neutral())
    }
}

/// Seconds one character occupies in [`synthesize_pcm`].
fn char_seconds(ch: char) -> f64 {
    if ch == ' ' {
        0.07
    } else if formants(ch).is_some() {
        0.11
    } else if ch.is_alphabetic() {
        0.055
    } else if matches!(ch, '.' | '!' | '?') {
        0.16
    } else {
        0.03
    }
}

/// Estimated spoken duration of `text`, matching the synth timing
/// (within one sample per character). Lets a timeline place a
/// voice line without synthesizing it first.
pub fn estimated_seconds(text: &str) -> f64 {
    text.to_lowercase().chars().map(char_seconds).sum()
}

/// One mouth-shape key for lip-sync, timed to the synth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viseme {
    pub start: f64, pub dur: f64,
    /// Jaw/mouth openness 0..1 (a = wide, m/b/p = closed).
    pub open: f32,
    /// Mouth width 0..1 (i/e = wide smile shape).
    pub width: f32,
    /// Lip rounding 0..1 (o/u).
    pub round: f32,
}

/// Lip-sync track for `text`, aligned with `synthesize_pcm`
/// timing (same per-char durations). Renderer/animator samples
/// the viseme at frame time and drives mouth blendshapes —
/// previously voice had no mouth timing at all.
pub fn viseme_track(text: &str) -> Vec<Viseme> {
    let mut t = 0.0f64;
    let mut out = Vec::new();
    for ch in text.to_lowercase().chars() {
        let dur = char_seconds(ch);
        let (open, width, round) = match ch {
            'a' => (0.95, 0.55, 0.0),
            'e' => (0.55, 0.95, 0.0),
            'i' | 'y' => (0.32, 1.0, 0.0),
            'o' => (0.72, 0.35, 0.95),
            'u' | 'w' => (0.42, 0.25, 1.0),
            'm' | 'b' | 'p' => (0.0, 0.45, 0.0),
            'f' | 'v' => (0.18, 0.7, 0.0),
            's' | 'z' | 'x' | 'c' => (0.22, 0.85, 0.0),
            c if c.is_alphabetic() => (0.30, 0.55, 0.0),
            _ => (0.05, 0.45, 0.0),
        };
        out.push(Viseme { start: t, dur, open, width, round });
        t += dur;
    }
    out
}

/// Sample the mouth shape at `time` seconds (smooth blend
/// between neighbouring visemes, no popping).
pub fn viseme_at(track: &[Viseme], time: f64) -> Viseme {
    if track.is_empty() {
        return Viseme { start: 0.0, dur: 0.0, open: 0.0, width: 0.45, round: 0.0 };
    }
    let idx = track.iter().rposition(|v| v.start <= time).unwrap_or(0);
    let cur = track[idx];
    if let Some(next) = track.get(idx + 1) {
        let blend_start = cur.start + cur.dur * 0.6;
        if time > blend_start && next.start > blend_start {
            let k = ((time - blend_start) / (next.start - blend_start)).clamp(0.0, 1.0) as f32;
            return Viseme { start: cur.start, dur: cur.dur,
                open: cur.open + (next.open - cur.open) * k,
                width: cur.width + (next.width - cur.width) * k,
                round: cur.round + (next.round - cur.round) * k };
        }
    }
    cur
}

/// Vowel formants (F1, F2) — rough textbook values.
fn formants(ch: char) -> Option<(f64, f64)> {
    match ch {
        'a' => Some((730.0, 1090.0)),
        'e' => Some((530.0, 1840.0)),
        'i' => Some((270.0, 2290.0)),
        'o' => Some((570.0, 840.0)),
        'u' => Some((300.0, 870.0)),
        _ => None,
    }
}

/// Synthesize speech-like audio: each character gets a short segment;
/// vowels are harmonic stacks through two formant resonances,
/// consonants are quieter noise/buzz, spaces are pauses.
/// Returns PCM16 mono samples at `sample_rate`.
pub fn synthesize_pcm(text: &str, voice: VoiceProfile, sample_rate: u32) -> Vec<i16> {
    let voice = voice.sanitized();
    if sample_rate == 0 { return Vec::new(); }
    let mut out: Vec<i16> = Vec::new();
    let mut phase = 0.0f64;
    let mut noise_state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next_noise = move || {
        noise_state ^= noise_state << 13;
        noise_state ^= noise_state >> 7;
        noise_state ^= noise_state << 17;
        (noise_state >> 40) as f64 / (1u64 << 24) as f64 - 0.5
    };
    let total_chars = text.chars().count().max(1) as f64;
    let question = text.trim_end().ends_with('?');
    let exclaim = text.trim_end().ends_with('!');
    for (ci, ch) in text.to_lowercase().chars().enumerate() {
        let dur = char_seconds(ch);
        let kind = if formants(ch).is_some() {
            1
        } else if ch.is_alphabetic() {
            2
        } else {
            0
        };
        let n = (dur * sample_rate as f64) as usize;
        let (f1, f2) = formants(ch).unwrap_or((500.0, 1500.0));
        for i in 0..n {
            let t = i as f64 / sample_rate as f64;
            // Sentence pitch contour (was flat per segment — the
            // main robotic tell): declination across the line,
            // final rise for questions, lift for exclamations.
            let pos = (ci as f64 + i as f64 / n.max(1) as f64) / total_chars;
            let contour = 1.06 - 0.16 * pos
                + if question && pos > 0.8 { (pos - 0.8) * 1.1 } else { 0.0 }
                + if exclaim { 0.07 } else { 0.0 };
            let f0 = voice.base_hz * contour
                * (1.0 - 0.04 * (i as f64 / n.max(1) as f64));
            phase += std::f64::consts::TAU * f0 / sample_rate as f64;
            // Envelope with a floor: full sine dips made every
            // character pulse and blurred word boundaries.
            let env = 0.35 + 0.65
                * ((i as f64 / n.max(1) as f64) * std::f64::consts::PI).sin();
            let frac = i as f64 / n.max(1) as f64;
            let sample = match kind {
                1 => {
                    // Harmonic stack weighted by formant proximity.
                    // Sharper resonances than Phase 0 so vowels are
                    // easier to tell apart.
                    let mut s = 0.0;
                    for h in 1..=16 {
                        let f = f0 * h as f64;
                        let w = (-((f - f1) / 160.0).powi(2)).exp()
                            + 0.85 * (-((f - f2) / 240.0).powi(2)).exp()
                            + 0.03;
                        s += w * (phase * h as f64).sin() / h as f64;
                    }
                    s * 0.6
                }
                2 => {
                    // Consonant classes sound different now (Phase 0
                    // used one buzz for all — words blurred):
                    // sibilants = bright noise, plosives = short
                    // burst then silence, nasals = low hum,
                    // liquids/glides = vowel-like formant tone.
                    match ch {
                        's' | 'z' | 'x' | 'c' =>
                            0.5 * next_noise() * (1.0 - frac * 0.4),
                        'f' | 'v' | 'h' =>
                            0.28 * next_noise() + 0.06 * phase.sin(),
                        'p' | 'b' | 't' | 'd' | 'k' | 'g' | 'q' =>
                            if frac < 0.35 {
                                0.45 * next_noise() * (1.0 - frac / 0.35)
                                    + 0.15 * phase.sin()
                            } else { 0.04 * phase.sin() },
                        'm' | 'n' =>
                            0.32 * (phase).sin()
                                + 0.14 * (phase * 2.0).sin(),
                        _ => // l r w y j and rest: formant-ish tone
                            0.3 * phase.sin()
                                + 0.12 * (std::f64::consts::TAU
                                    * f1 * t).sin()
                                + 0.04 * next_noise(),
                    }
                }
                _ => 0.0,
            };
            let v = (sample * env * voice.energy).clamp(-1.0, 1.0);
            out.push((v * i16::MAX as f64 * 0.8) as i16);
        }
    }
    out
}

/// Write PCM16 mono WAV bytes (RIFF header, no deps).
pub fn wav_bytes(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&sample_rate.to_le_bytes());
    b.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    b.extend_from_slice(&2u16.to_le_bytes()); // block align
    b.extend_from_slice(&16u16.to_le_bytes()); // bits
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

/// Convenience: text -> WAV bytes at 22050 Hz.
pub fn synthesize_wav(text: &str, voice: VoiceProfile) -> Vec<u8> {
    wav_bytes(&synthesize_pcm(text, voice, 22050), 22050)
}

/// Pluggable text-to-speech engine. The formant synth is the
/// always-available offline fallback; a neural engine (local model
/// or service) plugs in behind this same interface so Killer
/// scripts (`hero.speak(...)`) never change when voices upgrade.
pub trait TtsEngine {
    /// Engine name for manifests/logs, e.g. "formant", "neural".
    fn name(&self) -> &'static str;
    /// Synthesize mono PCM16 at `sample_rate`.
    fn synthesize(&self, text: &str, voice: VoiceProfile,
                  sample_rate: u32) -> Result<Vec<i16>, TtsError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TtsError {
    /// Neural engine selected but no backend configured.
    NotConfigured(String),
    /// Backend ran but failed / returned unusable audio.
    Backend(String),
    /// Caller asked for something no engine should attempt
    /// (empty text, absurd sample rate, over-long line).
    InvalidInput(String),
}

impl std::fmt::Display for TtsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TtsError::NotConfigured(m) => write!(f, "neural TTS not configured: {m}"),
            TtsError::Backend(m) => write!(f, "TTS backend failed: {m}"),
            TtsError::InvalidInput(m) => write!(f, "invalid TTS input: {m}"),
        }
    }
}

/// Shared request validation for every engine, so a bad line
/// fails the same way on formant and neural instead of one
/// engine returning empty audio and the other spawning a
/// backend process for nothing.
pub fn validate_request(text: &str, sample_rate: u32) -> Result<(), TtsError> {
    if text.trim().is_empty() {
        return Err(TtsError::InvalidInput("text is empty".into()));
    }
    if text.chars().count() > 2000 {
        return Err(TtsError::InvalidInput(
            "text over 2000 chars; split the line".into()));
    }
    if !(8_000..=48_000).contains(&sample_rate) {
        return Err(TtsError::InvalidInput(format!(
            "sample_rate {sample_rate} outside 8000..=48000")));
    }
    Ok(())
}
impl std::error::Error for TtsError {}

/// Offline formant engine (current default). Robotic but instant,
/// deterministic, zero-dependency.
pub struct FormantTts;
impl TtsEngine for FormantTts {
    fn name(&self) -> &'static str { "formant" }
    fn synthesize(&self, text: &str, voice: VoiceProfile,
                  sample_rate: u32) -> Result<Vec<i16>, TtsError> {
        validate_request(text, sample_rate)?;
        Ok(synthesize_pcm(text, voice, sample_rate))
    }
}

/// Neural TTS interface stub. Honest state: no model is bundled
/// and no network call is made. Configure a backend command via
/// `KILLER_NEURAL_TTS_CMD` (a program that reads text on stdin and
/// writes PCM16 mono WAV on stdout) to enable it; until then
/// `synthesize` returns `NotConfigured` and callers fall back to
/// [`FormantTts`] — never fake neural audio.
pub struct NeuralTts {
    pub command: Option<String>,
}
impl NeuralTts {
    pub fn from_env() -> Self {
        Self { command: std::env::var("KILLER_NEURAL_TTS_CMD")
            .ok().filter(|s| !s.trim().is_empty()) }
    }
    pub fn is_configured(&self) -> bool {
        self.command.as_deref().is_some_and(|c| !c.trim().is_empty())
    }
}
impl TtsEngine for NeuralTts {
    fn name(&self) -> &'static str { "neural" }
    fn synthesize(&self, text: &str, _voice: VoiceProfile,
                  sample_rate: u32) -> Result<Vec<i16>, TtsError> {
        validate_request(text, sample_rate)?;
        let cmd = self.command.as_deref()
            .filter(|c| !c.trim().is_empty())
            .ok_or_else(|| {
                TtsError::NotConfigured(
                    "set KILLER_NEURAL_TTS_CMD to a TTS program \
                     (text on stdin, PCM16 WAV on stdout)".into())
            })?;
        // Backend contract: `sh -c "$KILLER_NEURAL_TTS_CMD"`,
        // env KILLER_TTS_SAMPLE_RATE set, text on stdin.
        use std::io::Write;
        let mut child = std::process::Command::new("sh")
            .arg("-c").arg(cmd)
            .env("KILLER_TTS_SAMPLE_RATE", sample_rate.to_string())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| TtsError::Backend(e.to_string()))?;
        // Backend may exit before reading stdin (bad command):
        // BrokenPipe there must not mask its stderr reason.
        if let Some(mut stdin) = child.stdin.take() {
            match stdin.write_all(text.as_bytes()) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
                Err(e) => return Err(TtsError::Backend(e.to_string())),
            }
        }
        let out = child.wait_with_output()
            .map_err(|e| TtsError::Backend(e.to_string()))?;
        if !out.status.success() {
            // Surface the backend's own error (truncated)
            // instead of a bare exit code nobody can act on.
            let err = String::from_utf8_lossy(&out.stderr);
            let err: String = err.trim().chars().take(200).collect();
            return Err(TtsError::Backend(if err.is_empty() {
                format!("exit {}", out.status)
            } else {
                format!("exit {}: {err}", out.status)
            }));
        }
        parse_pcm16_wav(&out.stdout, sample_rate)
    }
}

/// Minimal PCM16 mono WAV reader for neural-backend output.
/// Rejects anything else instead of guessing: chunks are
/// walked properly (fmt need not sit at a fixed offset — some
/// backends emit LIST/fact first), a truncated data chunk is
/// an error rather than silently short audio, and silent or
/// implausibly short/long audio is rejected so the caller
/// falls back to formant instead of shipping a silent
/// "neural" line.
fn parse_pcm16_wav(bytes: &[u8], want_rate: u32)
    -> Result<Vec<i16>, TtsError>
{
    let bad = |m: &str| TtsError::Backend(m.into());
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF"
        || &bytes[8..12] != b"WAVE" {
        return Err(bad("backend output is not a WAV file"));
    }
    let u16le = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]);
    let u32le = |o: usize| u32::from_le_bytes(
        [bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
    let (mut fmt_ok, mut data, mut src_rate) = (false, None, 0u32);
    let mut o = 12usize;
    while o + 8 <= bytes.len() {
        let size = u32le(o + 4) as usize;
        let body_start = o + 8;
        if body_start + size > bytes.len() {
            return Err(bad("backend WAV chunk truncated"));
        }
        match &bytes[o..o + 4] {
            b"fmt " => {
                if size < 16 { return Err(bad("backend WAV fmt too small")); }
                if u16le(body_start) != 1 || u16le(body_start + 2) != 1
                    || u16le(body_start + 14) != 16 {
                    return Err(bad("backend WAV must be PCM16 mono"));
                }
                src_rate = u32le(body_start + 4);
                if src_rate == 0 {
                    return Err(bad("backend WAV sample rate is 0"));
                }
                fmt_ok = true;
            }
            b"data" => data = Some(&bytes[body_start..body_start + size]),
            _ => {}
        }
        o = body_start + size + (size & 1);
    }
    if !fmt_ok { return Err(bad("backend WAV has no fmt chunk")); }
    let data = data.ok_or_else(|| bad("no data chunk"))?;
    let pcm: Vec<i16> = data.chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    if pcm.len() < (src_rate as usize / 20).max(1) {
        return Err(bad("backend audio too short (<50ms)"));
    }
    if pcm.len() > src_rate as usize * 120 {
        return Err(bad("backend audio too long (>120s)"));
    }
    let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    if peak < 100 {
        return Err(bad("backend audio is silent"));
    }
    Ok(resample_pcm(&pcm, src_rate, want_rate))
}

/// Linear-interpolation resample (Piper 22050Hz -> movie
/// 44100Hz). Why not reject: rate mismatch made every real
/// Piper line fall back to robotic formant.
pub fn resample_pcm(pcm: &[i16], src_rate: u32, dst_rate: u32) -> Vec<i16> {
    if src_rate == dst_rate || pcm.is_empty() || src_rate == 0 {
        return pcm.to_vec();
    }
    let out_len = ((pcm.len() as u64 * dst_rate as u64)
        / src_rate as u64).max(1) as usize;
    (0..out_len).map(|i| {
        let pos = i as f64 * src_rate as f64 / dst_rate as f64;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let a = pcm[idx.min(pcm.len() - 1)] as f32;
        let b = pcm[(idx + 1).min(pcm.len() - 1)] as f32;
        (a + (b - a) * frac).round() as i16
    }).collect()
}

/// Result of [`synthesize_best_report`]: which engine really
/// produced the audio, and — when neural was configured but
/// failed — why it fell back. The old silent fallback meant a
/// broken neural backend looked exactly like "no backend",
/// so nobody could tell robotic audio was a failure.
#[derive(Clone, Debug)]
pub struct TtsOutcome {
    pub engine: &'static str,
    pub samples: Vec<i16>,
    /// `None` when neural succeeded or was never configured;
    /// `Some(reason)` when a configured neural backend failed
    /// and formant audio was substituted.
    pub fallback_reason: Option<String>,
}

/// Best available voice with honest reporting: neural when
/// configured and working, formant otherwise.
pub fn synthesize_best_with(neural: &NeuralTts, text: &str,
                            voice: VoiceProfile,
                            sample_rate: u32) -> TtsOutcome {
    if neural.is_configured() {
        match neural.synthesize(text, voice, sample_rate) {
            Ok(samples) => return TtsOutcome {
                engine: "neural", samples, fallback_reason: None },
            Err(e) => return TtsOutcome {
                engine: "formant",
                samples: synthesize_pcm(text, voice, sample_rate),
                fallback_reason: Some(e.to_string()) },
        }
    }
    TtsOutcome { engine: "formant",
                 samples: synthesize_pcm(text, voice, sample_rate),
                 fallback_reason: None }
}

pub fn synthesize_best_report(text: &str, voice: VoiceProfile,
                              sample_rate: u32) -> TtsOutcome {
    synthesize_best_with(&NeuralTts::from_env_preset(), text, voice, sample_rate)
}

/// Best available voice: neural when configured and working,
/// formant otherwise. Returns (engine name actually used, PCM) so
/// manifests never claim neural audio that is really formant.
/// Prefer [`synthesize_best_report`] — it also says *why* a
/// configured neural backend fell back.
/// Language-aware best voice: per-language Piper model when
/// set (KILLER_PIPER_MODEL_TE etc.), else generic preset.
pub fn synthesize_best_lang(text: &str, lang: &str,
                            voice: VoiceProfile,
                            sample_rate: u32) -> TtsOutcome {
    let neural = NeuralTts::piper_for_lang(lang)
        .unwrap_or_else(NeuralTts::from_env_preset);
    synthesize_best_with(&neural, text, voice, sample_rate)
}

pub fn synthesize_best(text: &str, voice: VoiceProfile,
                       sample_rate: u32) -> (&'static str, Vec<i16>) {
    let out = synthesize_best_report(text, voice, sample_rate);
    (out.engine, out.samples)
}

/// Gap #4 — neural TTS backend presets + doctor.
///
/// Honest state: no neural model is bundled in this repo and
/// none is downloaded automatically. Piper is a real local
/// neural TTS; when Sai installs it and supplies a voice model
/// (.onnx), this preset wires it behind the same interface.
/// Until then the doctor says exactly what is missing and the
/// formant fallback is used — never fake neural audio.
impl NeuralTts {
    /// Piper preset: reads text on stdin, writes WAV to stdout
    /// (`--output_file -`). Model path is shell-quoted.
    pub fn piper(model_path: &str) -> Self {
        let quoted = format!("'{}'", model_path.replace('\'', "'\\''"));
        Self { command: Some(format!(
            "piper --model {quoted} --output_file -")) }
    }
    /// Per-language model: KILLER_PIPER_MODEL_TE / _HI / _EN
    /// wins for that language, else generic KILLER_PIPER_MODEL.
    /// Why: one Piper voice cannot speak English, Telugu and
    /// Hindi; Fruit Fight ships all three.
    pub fn piper_for_lang(lang: &str) -> Option<Self> {
        let key = format!("KILLER_PIPER_MODEL_{}",
                          lang.trim().to_ascii_uppercase());
        if let Ok(m) = std::env::var(&key) {
            if !m.trim().is_empty() { return Some(Self::piper(m.trim())); }
        }
        if let Ok(m) = std::env::var("KILLER_PIPER_MODEL") {
            if !m.trim().is_empty() { return Some(Self::piper(m.trim())); }
        }
        None
    }
    /// Env preset: KILLER_PIPER_MODEL wins, else generic
    /// KILLER_NEURAL_TTS_CMD.
    pub fn from_env_preset() -> Self {
        if let Ok(m) = std::env::var("KILLER_PIPER_MODEL") {
            if !m.trim().is_empty() { return Self::piper(m.trim()); }
        }
        Self::from_env()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TtsDoctor {
    pub neural_configured: bool,
    pub piper_on_path: bool,
    pub piper_model_set: bool,
    pub piper_model_exists: bool,
    /// Languages (en/te/hi) with an existing Piper model file.
    pub languages_ready: Vec<&'static str>,
    pub summary: String,
}

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|d| d.join(program).is_file())
    })
}

/// Check neural TTS readiness without synthesizing anything.
pub fn tts_doctor() -> TtsDoctor {
    let model = std::env::var("KILLER_PIPER_MODEL").ok()
        .filter(|m| !m.trim().is_empty());
    let piper_on_path = on_path("piper");
    let model_exists = model.as_deref()
        .is_some_and(|m| std::path::Path::new(m.trim()).is_file());
    let neural_configured = NeuralTts::from_env_preset().is_configured();
    let summary = if piper_on_path && model_exists {
        "neural TTS ready: piper + model found".to_string()
    } else if neural_configured {
        "neural TTS command configured (unverified until first line)".to_string()
    } else {
        let mut missing = Vec::new();
        if !piper_on_path { missing.push("piper program not on PATH"); }
        if model.is_none() { missing.push("KILLER_PIPER_MODEL not set"); }
        else if !model_exists { missing.push("piper model file not found"); }
        format!("neural TTS not ready: {}; formant fallback in use",
                missing.join(", "))
    };
    let languages_ready: Vec<&'static str> = ["en", "te", "hi"]
        .into_iter().filter(|lang| {
            let key = format!("KILLER_PIPER_MODEL_{}",
                              lang.to_ascii_uppercase());
            std::env::var(&key).ok()
                .filter(|m| !m.trim().is_empty())
                .or_else(|| model.clone())
                .is_some_and(|m| std::path::Path::new(m.trim()).is_file())
        }).collect();
    TtsDoctor { neural_configured, piper_on_path,
                piper_model_set: model.is_some(),
                piper_model_exists: model_exists,
                languages_ready, summary }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viseme_track_aligns_with_synth_timing() {
        let text = "Mama focus!";
        let track = viseme_track(text);
        let total: f64 = track.iter().map(|v| v.dur).sum();
        assert!((total - estimated_seconds(text)).abs() < 1e-9);
        // 'M' closed, 'a' wide open, 'o' rounded.
        assert_eq!(track[0].open, 0.0);
        assert!(track[1].open > 0.9);
        let o = track.iter().find(|v| v.round > 0.9).unwrap();
        assert!(o.open > 0.6);
        // Sampling blends, never pops outside 0..1.
        for i in 0..50 {
            let v = viseme_at(&track, total * i as f64 / 49.0);
            assert!((0.0..=1.0).contains(&v.open));
        }
        assert_eq!(viseme_at(&[], 1.0).open, 0.0);
    }

    #[test]
    fn pitch_contour_question_differs_from_statement() {
        let a = synthesize_pcm("banana dance.", VoiceProfile::ninja(), 22050);
        let b = synthesize_pcm("banana dance?", VoiceProfile::ninja(), 22050);
        assert_eq!(a.len(), b.len());
        assert_ne!(a, b, "question contour must change audio");
    }

    #[test]
    fn parses_hero_clip_english_and_telugu_mix() {
        assert_eq!(
            parse_command("Banana dance cheyyi mama"),
            VoiceCommand::Play { hero: "BananaNinja".into(), clip: "dance".into() }
        );
        assert_eq!(
            parse_command("melon flex"),
            VoiceCommand::Play { hero: "WatermelonFighter".into(), clip: "flex".into() }
        );
        assert_eq!(
            parse_command("please strawberry cape landing cheyu"),
            VoiceCommand::Play { hero: "StrawberryHero".into(), clip: "cape_landing".into() }
        );
    }

    #[test]
    fn parses_camera_render_review_stop() {
        assert_eq!(parse_command("camera zoom in"),
            VoiceCommand::Camera { move_name: "zoom_in".into() });
        assert_eq!(parse_command("orbit left cheyyi"),
            VoiceCommand::Camera { move_name: "orbit_left".into() });
        assert_eq!(parse_command("movie render cheyyi"), VoiceCommand::Render);
        assert_eq!(parse_command("score cheppu review"), VoiceCommand::Review);
        assert_eq!(parse_command("aapu mama"), VoiceCommand::Stop);
    }

    #[test]
    fn unknown_goes_to_brain() {
        match parse_command("quantum ante enti mama") {
            VoiceCommand::Unknown(t) => assert!(t.contains("quantum")),
            other => panic!("expected Unknown, got {other:?}"),
        }
    }

    #[test]
    fn longest_clip_phrase_wins() {
        // "kick" must not shadow "flying kick"; "ninja kick" spoken
        // with a space must reach the ninja_kick clip.
        assert_eq!(parse_command("banana flying kick cheyyi"),
            VoiceCommand::Play { hero: "BananaNinja".into(), clip: "flying_kick".into() });
        assert_eq!(parse_command("banana ninja kick"),
            VoiceCommand::Play { hero: "BananaNinja".into(), clip: "ninja_kick".into() });
        assert_eq!(parse_command("melon superhero landing").action(),
            "play:WatermelonFighter:superhero_landing");
        assert_eq!(parse_command("camera zoom in").action(), "camera:zoom_in");
        assert_eq!(parse_command("render cheyyi").action(), "render");
    }

    #[test]
    fn hero_voice_and_duration_match_synth() {
        assert_eq!(hero_voice("BananaNinja").0, "ninja");
        assert_eq!(hero_voice("WatermelonFighter").0, "hero");
        assert_eq!(hero_voice("melon").0, "hero");
        assert_eq!(hero_voice("StrawberryHero").0, "bright");
        assert_eq!(hero_voice("GrapesHero").0, "cool");
        assert_eq!(hero_voice("Durian").0, "neutral");
        assert_ne!(hero_voice("BananaNinja").1.base_hz,
                   hero_voice("StrawberryHero").1.base_hz);
        let text = "Yummy yummy! Dance cheyyi mama.";
        let pcm = synthesize_pcm(text, VoiceProfile::neutral(), 22050);
        let actual = pcm.len() as f64 / 22050.0;
        assert!((estimated_seconds(text) - actual).abs() < 0.01,
            "estimated {} vs actual {actual}", estimated_seconds(text));
        assert_eq!(estimated_seconds(""), 0.0);
    }

    #[test]
    fn synth_wav_is_valid_and_not_silent() {
        let wav = synthesize_wav("Watermelon Fighter! Never give up!", VoiceProfile::hero());
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert!(wav.len() > 44 + 22050, "at least ~0.5s of audio, got {}", wav.len());
        let pcm = synthesize_pcm("yummy yummy mango", VoiceProfile::bright(), 22050);
        let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(peak > 3000, "peak too quiet: {peak}");
        // Different voices -> different audio.
        let a = synthesize_pcm("hello", VoiceProfile::hero(), 22050);
        let b = synthesize_pcm("hello", VoiceProfile::bright(), 22050);
        assert_ne!(a, b);
    }

    #[test]
    fn consonant_classes_sound_different() {
        let v = VoiceProfile::neutral();
        let s = synthesize_pcm("sss", v, 22050);
        let m = synthesize_pcm("mmm", v, 22050);
        let p = synthesize_pcm("ppp", v, 22050);
        assert_ne!(s, m);
        assert_ne!(s, p);
        assert_ne!(m, p);
        // Sibilant carries real energy (was a quiet buzz before).
        let peak = s.iter().map(|x| x.unsigned_abs()).max().unwrap();
        assert!(peak > 3000, "sibilant too quiet: {peak}");
    }

    #[test]
    fn neural_stub_is_honest_and_falls_back() {
        let neural = NeuralTts { command: None };
        assert!(!neural.is_configured());
        assert_eq!(neural.name(), "neural");
        match neural.synthesize("hello", VoiceProfile::neutral(), 44100) {
            Err(TtsError::NotConfigured(_)) => {}
            other => panic!("expected NotConfigured, got {other:?}"),
        }
        // Formant engine behind the same trait works.
        let pcm = FormantTts
            .synthesize("hello", VoiceProfile::neutral(), 44100)
            .unwrap();
        assert!(!pcm.is_empty());
        assert_eq!(FormantTts.name(), "formant");
    }

    #[test]
    fn tts_input_validation_and_profile_sanitizing() {
        let v = VoiceProfile::neutral();
        assert!(matches!(FormantTts.synthesize("  ", v, 44100),
            Err(TtsError::InvalidInput(_))));
        assert!(matches!(FormantTts.synthesize("hello", v, 0),
            Err(TtsError::InvalidInput(_))));
        assert!(matches!(FormantTts.synthesize("hello", v, 192_000),
            Err(TtsError::InvalidInput(_))));
        assert!(validate_request(&"a".repeat(2001), 44100).is_err());
        assert!(validate_request("hello", 44100).is_ok());
        // Whitespace-only command is not configured.
        let blank = NeuralTts { command: Some("   ".into()) };
        assert!(!blank.is_configured());
        assert!(matches!(blank.synthesize("hello", v, 44100),
            Err(TtsError::NotConfigured(_))));
        // NaN profile used to yield silent/garbage PCM.
        let bad = VoiceProfile { base_hz: f64::NAN, energy: f64::INFINITY };
        let pcm = synthesize_pcm("hello mama", bad, 22050);
        let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(peak > 1000, "sanitized profile silent: {peak}");
        assert!(synthesize_pcm("hello", v, 0).is_empty());
    }

    #[test]
    fn neural_fallback_reports_reason_and_success_is_neural() {
        let v = VoiceProfile::neutral();
        // Configured but failing backend: formant audio, with
        // the reason reported instead of swallowed.
        let failing = NeuralTts {
            command: Some("echo boom >&2; exit 3".into()) };
        let out = synthesize_best_with(&failing, "hello", v, 44100);
        assert_eq!(out.engine, "formant");
        assert!(!out.samples.is_empty());
        let reason = out.fallback_reason.expect("reason reported");
        assert!(reason.contains("boom"), "{reason}");
        // Unconfigured: formant, no fallback reason.
        let none = NeuralTts { command: None };
        let out = synthesize_best_with(&none, "hello", v, 44100);
        assert_eq!(out.engine, "formant");
        assert!(out.fallback_reason.is_none());
        // Working backend (cat a real WAV): neural, no reason.
        // Quoted: a Windows path has backslashes, which sh eats.
        let pcm = synthesize_pcm("hello neural", v, 44100);
        let path = std::env::temp_dir()
            .join(format!("killer_voice_test_{}.wav", std::process::id()));
        std::fs::write(&path, wav_bytes(&pcm, 44100)).unwrap();
        let working = NeuralTts {
            command: Some(format!("cat '{}'", path.display())) };
        let out = synthesize_best_with(&working, "hello neural", v, 44100);
        let _ = std::fs::remove_file(&path);
        assert_eq!(out.engine, "neural");
        assert_eq!(out.samples, pcm);
        assert!(out.fallback_reason.is_none());
    }

    #[test]
    fn neural_wav_parser_rejects_silent_and_truncated() {
        let v = VoiceProfile::neutral();
        // Silent backend audio must not ship as a neural line.
        let silent = wav_bytes(&vec![0i16; 44100], 44100);
        assert!(parse_pcm16_wav(&silent, 44100).is_err());
        // Too short.
        let short = wav_bytes(&vec![9000i16; 100], 44100);
        assert!(parse_pcm16_wav(&short, 44100).is_err());
        // Truncated data chunk (declared size > bytes present).
        let pcm = synthesize_pcm("hello", v, 44100);
        let mut wav = wav_bytes(&pcm, 44100);
        wav.truncate(wav.len() - 1000);
        assert!(parse_pcm16_wav(&wav, 44100).is_err());
        // Extra LIST chunk before fmt: chunk walk must cope
        // (fixed-offset fmt parsing rejected this).
        let full = wav_bytes(&pcm, 44100);
        let mut with_list = Vec::new();
        with_list.extend_from_slice(&full[0..12]);
        with_list.extend_from_slice(b"LIST");
        with_list.extend_from_slice(&4u32.to_le_bytes());
        with_list.extend_from_slice(b"INFO");
        with_list.extend_from_slice(&full[12..]);
        assert_eq!(parse_pcm16_wav(&with_list, 44100).unwrap(), pcm);
    }

    #[test]
    fn neural_wav_parser_validates() {
        let pcm = synthesize_pcm("hello", VoiceProfile::neutral(), 44100);
        let wav = wav_bytes(&pcm, 44100);
        assert_eq!(parse_pcm16_wav(&wav, 44100).unwrap(), pcm);
        // Rate mismatch now resamples (Piper 22050 vs movie 44100)
        // instead of rejecting real neural audio.
        assert_eq!(parse_pcm16_wav(&wav, 22050).unwrap().len(),
                   pcm.len() / 2);
        assert!(parse_pcm16_wav(b"not a wav at all........", 44100).is_err());
        assert!(parse_pcm16_wav(&[], 44100).is_err());
    }

    #[test]
    fn piper_preset_and_doctor_are_honest() {
        let n = NeuralTts::piper("/tmp/my voice.onnx");
        assert!(n.is_configured());
        assert!(n.command.as_deref().unwrap()
            .contains("piper --model '/tmp/my voice.onnx'"));
        let d = tts_doctor();
        // Whatever the machine has, summary must match reality:
        // ready only if piper + model both verified present.
        if d.summary.starts_with("neural TTS ready") {
            assert!(d.piper_on_path && d.piper_model_exists);
        }
        assert!(!d.summary.is_empty());
    }
}

#[cfg(test)]
mod neural_setup_tests {
    use super::*;
    fn wav(rate: u32, samples: &[i16]) -> Vec<u8> {
        let mut b = Vec::new();
        let data_len = (samples.len() * 2) as u32;
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data_len).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data_len.to_le_bytes());
        for s in samples { b.extend_from_slice(&s.to_le_bytes()); }
        b
    }
    #[test]
    fn piper_rate_wav_is_resampled_not_rejected() {
        // Piper voice rate 22050, movie wants 44100.
        let samples: Vec<i16> = (0..2205)
            .map(|i| ((i % 100) as i16 - 50) * 200).collect();
        let out = parse_pcm16_wav(&wav(22050, &samples), 44100).unwrap();
        assert_eq!(out.len(), 4410);
        assert!(out.iter().any(|s| s.unsigned_abs() > 1000));
        // Same rate passes through unchanged.
        let same = parse_pcm16_wav(&wav(44100, &samples), 44100).unwrap();
        assert_eq!(same, samples);
    }
    #[test]
    fn resample_edges() {
        assert_eq!(resample_pcm(&[100, -100], 22050, 22050),
                   vec![100, -100]);
        assert!(resample_pcm(&[], 22050, 44100).is_empty());
        let down = resample_pcm(&vec![1000; 4410], 44100, 22050);
        assert_eq!(down.len(), 2205);
        assert!(down.iter().all(|&s| s == 1000));
    }
}
