//! Camera engine (Killer 3.0): lens presets (24/35/50/85mm),
//! cinematic keyframe paths with smooth interpolation, deterministic
//! handheld/impact shake, and focus tracking for depth of field.
//! Scripted from Killer: studio.lens(50), studio.camera_path(...),
//! studio.shake(...), studio.focus_track(hero).

use crate::math::Vec3;
use crate::scene::Camera;

/// Full-frame vertical FOV for a focal length (24mm sensor height).
pub fn lens_fov_degrees(mm: f32) -> f32 {
    let mm = mm.clamp(8.0, 300.0);
    2.0 * (12.0 / mm).atan().to_degrees()
}

pub const LENS_PRESETS: [f32; 4] = [24.0, 35.0, 50.0, 85.0];

impl Camera {
    pub fn set_lens(&mut self, mm: f32) {
        self.lens_mm = mm.clamp(8.0, 300.0);
        self.fov_degrees = lens_fov_degrees(self.lens_mm);
    }
    /// Focus distance for DOF: distance to the tracked target.
    pub fn focus_distance(&self) -> f32 {
        if self.focus_distance > 0.0 {
            self.focus_distance
        } else {
            (self.target - self.position).length()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraKey {
    pub time: f32,
    pub position: Vec3,
    pub target: Vec3,
    pub lens_mm: f32,
}

/// Cinematic camera path: keyframed position/target/lens with
/// smootherstep easing between keys (no velocity pops at keys).
#[derive(Clone, Debug, Default)]
pub struct CameraPath {
    pub keys: Vec<CameraKey>,
}

fn smootherstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

impl CameraPath {
    pub fn new(mut keys: Vec<CameraKey>) -> CameraPath {
        keys.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
        CameraPath { keys }
    }
    pub fn duration(&self) -> f32 {
        self.keys.last().map(|k| k.time).unwrap_or(0.0)
    }
    pub fn sample(&self, t: f32) -> Option<Camera> {
        let first = self.keys.first()?;
        let last = self.keys.last()?;
        let to_cam = |k: &CameraKey| {
            let mut cam = Camera { position: k.position, target: k.target,
                                   fov_degrees: 42.0, lens_mm: k.lens_mm,
                                   focus_distance: 0.0, aperture: 0.0 };
            cam.set_lens(k.lens_mm);
            cam
        };
        if t <= first.time { return Some(to_cam(first)); }
        if t >= last.time { return Some(to_cam(last)); }
        for pair in self.keys.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if t >= a.time && t <= b.time {
                let span = (b.time - a.time).max(1e-6);
                let u = smootherstep((t - a.time) / span);
                // Catmull-Rom-ish arc: lift midpoint slightly for
                // crane feel when the move is long.
                let mut pos = a.position.lerp(b.position, u);
                let travel = (b.position - a.position).length();
                if travel > 3.0 {
                    pos.y += (u * std::f32::consts::PI).sin() * travel * 0.045;
                }
                let lens = a.lens_mm + (b.lens_mm - a.lens_mm) * u;
                let mut cam = Camera { position: pos,
                                       target: a.target.lerp(b.target, u),
                                       fov_degrees: 42.0, lens_mm: lens,
                                       focus_distance: 0.0, aperture: 0.0 };
                cam.set_lens(lens);
                return Some(cam);
            }
        }
        Some(to_cam(last))
    }
}

/// Deterministic camera shake: layered sinusoids, amplitude decays
/// after an impact time. Same (t, seed) = same offset (regression
/// safe), unlike random shake.
pub fn shake_offset(t: f32, impact_time: f32, amplitude: f32, seed: u64) -> Vec3 {
    let age = t - impact_time;
    if age < 0.0 || amplitude <= 0.0 { return Vec3::ZERO; }
    let decay = (-age * 3.2).exp();
    let s = seed as f32 * 0.618;
    let a = amplitude * decay;
    Vec3::new(
        a * ((t * 39.0 + s).sin() + 0.6 * (t * 61.0 + s * 2.0).sin()),
        a * ((t * 47.0 + s * 1.3).cos() + 0.6 * (t * 71.0 + s).sin()),
        a * 0.5 * (t * 53.0 + s * 0.7).sin(),
    )
}

/// Handheld drift: gentle low-frequency wander for cinematic shots.
pub fn handheld_offset(t: f32, amplitude: f32, seed: u64) -> Vec3 {
    let s = seed as f32 * 1.618;
    Vec3::new(
        amplitude * (t * 0.9 + s).sin(),
        amplitude * 0.7 * (t * 1.3 + s * 2.0).sin(),
        amplitude * 0.4 * (t * 0.7 + s).cos(),
    )
}

// ---------------------------------------------------------- A11 shots
/// Cinematic shot authored in Killer for one movie segment
/// (roadmap A11): `studio.shot("dolly" [, amount])` before the
/// segment's `studio.play(...)`. The move eases (smootherstep)
/// across the whole segment. No shot authored = the legacy
/// per-segment orbit, frame for frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind { Static, Dolly, Orbit, LowAngle, CloseUp, Crane }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotSpec {
    pub kind: ShotKind,
    /// Strength 0..=2 for dolly/low_angle/close_up/crane
    /// (dolly negative = pull back); degrees -180..=180 for orbit.
    pub amount: f32,
}

/// Camera placement for one instant of a shot, relative to the
/// segment's authored orbit (angle/radius/target).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotSample {
    pub angle: f32,
    pub radius: f32,
    /// Camera height offset above the look-at target.
    pub height: f32,
    pub target_y: f32,
    /// Lens multiplier vs the movie lens (close-up telephoto
    /// compression, low-angle wide hero lens).
    pub lens_scale: f32,
    /// Extra DOF aperture at this instant (close-up focus falloff).
    pub aperture_boost: f32,
}

impl ShotSpec {
    pub fn new(name: &str, amount: Option<f32>) -> Result<ShotSpec, String> {
        let kind = match name.to_ascii_lowercase().replace([' ', '-'], "_").as_str() {
            "static" | "locked" => ShotKind::Static,
            "dolly" | "push_in" | "push" => ShotKind::Dolly,
            "pull_back" | "dolly_out" => {
                return ShotSpec::new("dolly", Some(-amount.unwrap_or(1.0)));
            }
            "orbit" | "arc" => ShotKind::Orbit,
            "low_angle" | "hero" => ShotKind::LowAngle,
            "close_up" | "closeup" | "cu" => ShotKind::CloseUp,
            "crane" | "rise" => ShotKind::Crane,
            other => return Err(format!(
                "unknown shot '{other}' (static/dolly/orbit/low_angle/close_up/crane)")),
        };
        let amount = amount.unwrap_or(match kind {
            ShotKind::Orbit => 35.0,
            _ => 1.0,
        });
        let range = match kind {
            ShotKind::Orbit => -180.0..=180.0,
            ShotKind::Dolly => -2.0..=2.0,
            _ => 0.0..=2.0,
        };
        if !range.contains(&amount) {
            return Err(format!("shot amount {amount} outside {range:?} for '{name}'"));
        }
        Ok(ShotSpec { kind, amount })
    }

    /// Eased placement at segment progress `u` (0..=1). `base_*`
    /// is the segment's legacy orbit framing; a static shot (and
    /// every shot at u=0 for dolly/orbit) reproduces it.
    pub fn sample(&self, u: f32, base_angle: f32, base_radius: f32,
                  base_height: f32, base_target_y: f32) -> ShotSample {
        let e = smootherstep(u);
        let a = self.amount;
        let mut s = ShotSample { angle: base_angle, radius: base_radius,
            height: base_height, target_y: base_target_y,
            lens_scale: 1.0, aperture_boost: 0.0 };
        match self.kind {
            ShotKind::Static => {}
            ShotKind::Dolly => {
                s.radius = (base_radius * (1.0 - 0.45 * a * e))
                    .max(base_radius * 0.22);
            }
            ShotKind::Orbit => {
                s.angle = base_angle + a.to_radians() * e;
            }
            ShotKind::LowAngle => {
                // Camera drops below the target and looks up:
                // heroic proportions, wide lens.
                s.height = base_height + (-1.15 * a - base_height) * e;
                s.target_y = base_target_y + 0.38 * a * e;
                s.radius = base_radius * (1.0 - 0.14 * a * e);
                s.lens_scale = 1.0 - 0.16 * a * e;
            }
            ShotKind::CloseUp => {
                s.radius = (base_radius * (1.0 - 0.56 * a * e))
                    .max(base_radius * 0.18);
                s.target_y = base_target_y + 0.58 * a * e;
                s.height = base_height + (0.22 - base_height) * e;
                s.lens_scale = 1.0 + 0.32 * a * e;
                s.aperture_boost = 0.28 * a * e;
            }
            ShotKind::Crane => {
                // Rise from a low start to a high reveal.
                s.height = -0.35 + (2.9 * a + 0.35) * e;
                s.radius = base_radius * (1.0 + 0.28 * a * e);
                s.target_y = base_target_y - 0.22 * a * e;
                s.lens_scale = 1.0 - 0.06 * a * e;
            }
        }
        s
    }
}

/// Picture transition into a segment (A11), authored with
/// `studio.transition("fade" [, seconds])` before `studio.play`.
/// Distinct from the A1 pose crossfade (`play(..., fade)`):
/// this fades the *picture* through black. Default is a cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionKind { Cut, Fade, Dip }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransitionSpec {
    pub kind: TransitionKind,
    pub seconds: f32,
}

impl Default for TransitionSpec {
    fn default() -> Self { TransitionSpec { kind: TransitionKind::Cut, seconds: 0.0 } }
}

impl TransitionSpec {
    pub fn new(name: &str, seconds: Option<f32>) -> Result<TransitionSpec, String> {
        let kind = match name.to_ascii_lowercase().as_str() {
            "cut" => TransitionKind::Cut,
            "fade" | "fade_in" => TransitionKind::Fade,
            "dip" | "dip_to_black" => TransitionKind::Dip,
            other => return Err(format!(
                "unknown transition '{other}' (cut/fade/dip)")),
        };
        let seconds = if kind == TransitionKind::Cut {
            0.0
        } else {
            seconds.unwrap_or(0.5)
        };
        if !(0.0..=3.0).contains(&seconds)
            || (kind != TransitionKind::Cut && seconds <= 0.0) {
            return Err(format!(
                "transition seconds {seconds} outside (0, 3] for '{name}'"));
        }
        Ok(TransitionSpec { kind, seconds })
    }
}

/// Picture brightness multiplier (0 = black, 1 = full) for a
/// frame `elapsed` seconds into a segment of `segment_seconds`,
/// given this segment's incoming transition and the *next*
/// segment's (a dip darkens the tail of this segment and the
/// head of the next, black exactly on the cut).
pub fn transition_brightness(incoming: TransitionSpec,
                             next: Option<TransitionSpec>,
                             elapsed: f32, segment_seconds: f32) -> f32 {
    let mut b = 1.0f32;
    if incoming.seconds > 0.0 && elapsed < incoming.seconds {
        let u = (elapsed / incoming.seconds).clamp(0.0, 1.0);
        b = b.min(match incoming.kind {
            TransitionKind::Cut => 1.0,
            // Fade-in from black; a dip's second half is the
            // same ramp (its first half darkened the last shot).
            TransitionKind::Fade | TransitionKind::Dip => smootherstep(u),
        });
    }
    if let Some(next) = next {
        if next.kind == TransitionKind::Dip && next.seconds > 0.0 {
            let remaining = segment_seconds - elapsed;
            if remaining < next.seconds {
                let u = (remaining / next.seconds).clamp(0.0, 1.0);
                b = b.min(smootherstep(u));
            }
        }
    }
    b.clamp(0.0, 1.0)
}

/// Color-grade preset authored in Killer (A11):
/// `studio.grade("blockbuster" [, strength])`. Applied to movie
/// frames only, after motion-blur accumulation; posters keep
/// their studio look. Strength 0 = identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradeSpec {
    pub saturation: f32,
    pub temperature: f32,
    pub contrast: f32,
    pub vignette: f32,
    pub grain: f32,
    pub strength: f32,
}

impl GradeSpec {
    pub fn new(name: &str, strength: Option<f32>) -> Result<GradeSpec, String> {
        let (saturation, temperature, contrast, vignette, grain) =
            match name.to_ascii_lowercase().replace([' ', '-'], "_").as_str() {
                "neutral" | "none" => (1.0, 0.0, 1.0, 0.0, 0.0),
                // Teal-shadow / warm-highlight blockbuster.
                "blockbuster" => (1.20, 0.20, 1.14, 0.55, 0.05),
                // Rich saturated toy-commercial look.
                "rich" | "vivid" => (1.28, 0.08, 1.09, 0.35, 0.0),
                "warm" => (1.10, 0.38, 1.05, 0.40, 0.03),
                "cool" => (1.06, -0.38, 1.08, 0.45, 0.03),
                "noir" => (0.04, -0.04, 1.28, 0.85, 0.14),
                other => return Err(format!(
                    "unknown grade '{other}' (neutral/blockbuster/rich/warm/cool/noir)")),
            };
        let strength = strength.unwrap_or(1.0);
        if !(0.0..=1.5).contains(&strength) {
            return Err(format!("grade strength {strength} outside 0..=1.5"));
        }
        Ok(GradeSpec { saturation, temperature, contrast,
                       vignette, grain, strength })
    }

    /// Grade one display-space pixel. `u`/`v` are frame
    /// coordinates 0..=1 (vignette), `seed` the frame number
    /// (deterministic grain). Strength blends toward identity.
    pub fn apply_pixel(&self, p: [u8; 3], u: f32, v: f32, seed: u64) -> [u8; 3] {
        if self.strength <= 0.0 { return p; }
        let s = self.strength;
        let sat = 1.0 + (self.saturation - 1.0) * s;
        let temp = self.temperature * s;
        let contrast = 1.0 + (self.contrast - 1.0) * s;
        let luma = 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32
            + 0.0722 * p[2] as f32;
        let gains = [1.0 + temp * 0.12, 1.0, 1.0 - temp * 0.14];
        // Vignette: radial falloff from frame center.
        let (dx, dy) = (u - 0.5, v - 0.5);
        let d = (dx * dx + dy * dy).sqrt() * 1.4142;
        let shade = 1.0 - self.vignette * s * 0.42
            * ((d - 0.55).max(0.0) / 0.45).clamp(0.0, 1.0);
        let noise = if self.grain > 0.0 {
            let mut h = ((u * 4096.0) as u64).wrapping_mul(0x9E3779B97F4A7C15)
                ^ ((v * 4096.0) as u64).wrapping_mul(0xC2B2AE3D27D4EB4F)
                ^ seed.wrapping_mul(0x165667B19E3779F9);
            h ^= h >> 29; h = h.wrapping_mul(0xBF58476D1CE4E5B9); h ^= h >> 32;
            ((h & 0xffff) as f32 / 65535.0 - 0.5) * self.grain * s * 36.0
        } else { 0.0 };
        let mut out = [0u8; 3];
        for c in 0..3 {
            let mut val = luma + (p[c] as f32 - luma) * sat;
            val *= gains[c];
            val = ((val / 255.0 - 0.5) * contrast + 0.5) * 255.0;
            out[c] = (val * shade + noise).clamp(0.0, 255.0) as u8;
        }
        out
    }
}

/// Movie-wide cinematic settings (A11). Defaults reproduce the
/// pre-A11 movie exactly: no letterbox, no grade, one motion
/// sample, authored aperture untouched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CinematicSettings {
    /// Letterbox aspect (width/height, e.g. 2.39 scope);
    /// 0 = off.
    pub letterbox_aspect: f32,
    pub grade: Option<GradeSpec>,
    /// Temporal motion-blur sub-frames per output frame (1=off).
    pub motion_blur_samples: u32,
    /// Shutter as a fraction of the frame interval (0..=1).
    pub motion_blur_shutter: f32,
    /// DOF aperture override 0..=1; None = studio.aperture.
    pub dof: Option<f32>,
}

impl Default for CinematicSettings {
    fn default() -> Self {
        CinematicSettings { letterbox_aspect: 0.0, grade: None,
            motion_blur_samples: 1, motion_blur_shutter: 0.5, dof: None }
    }
}

impl CinematicSettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.letterbox_aspect != 0.0
            && !(1.0..=3.0).contains(&self.letterbox_aspect) {
            return Err(format!(
                "letterbox aspect {} outside 0 (off) or 1..=3",
                self.letterbox_aspect));
        }
        if !(1..=8).contains(&self.motion_blur_samples) {
            return Err(format!(
                "motion_blur samples {} outside 1..=8",
                self.motion_blur_samples));
        }
        if !(0.0..=1.0).contains(&self.motion_blur_shutter) {
            return Err(format!(
                "motion_blur shutter {} outside 0..=1",
                self.motion_blur_shutter));
        }
        if let Some(d) = self.dof {
            if !(0.0..=1.0).contains(&d) {
                return Err(format!("dof {d} outside 0..=1"));
            }
        }
        Ok(())
    }

    /// Sub-frame sample times for one output frame at `t` with
    /// frame interval `dt`, centered on `t`, clamped to the
    /// movie. One sample (blur off) returns exactly `[t]`.
    pub fn sample_times(&self, t: f32, dt: f32, total: f32) -> Vec<f32> {
        let n = self.motion_blur_samples.max(1);
        if n == 1 || self.motion_blur_shutter <= 0.0 {
            return vec![t];
        }
        (0..n).map(|i| {
            let f = i as f32 / (n - 1) as f32 - 0.5;
            (t + f * self.motion_blur_shutter * dt).clamp(0.0, total)
        }).collect()
    }
}

/// Letterbox bar sizes (left/right, top/bottom) in pixels to fit
/// `aspect` inside a `width`x`height` frame. Aspect 0 = no bars.
pub fn letterbox_bars(width: u32, height: u32, aspect: f32) -> (u32, u32) {
    if aspect <= 0.0 || width == 0 || height == 0 { return (0, 0); }
    let frame_aspect = width as f32 / height as f32;
    if frame_aspect > aspect {
        let active_w = (height as f32 * aspect).round() as u32;
        ((width.saturating_sub(active_w)) / 2, 0)
    } else {
        let active_h = (width as f32 / aspect).round() as u32;
        (0, (height.saturating_sub(active_h)) / 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lens_presets_fov() {
        // 24mm wide, 85mm portrait telephoto: monotonic, sane values.
        let fovs: Vec<f32> = LENS_PRESETS.iter().map(|mm| lens_fov_degrees(*mm)).collect();
        assert!(fovs.windows(2).all(|w| w[0] > w[1]), "{fovs:?}");
        assert!((fovs[0] - 53.1).abs() < 1.5, "24mm vertical fov {}", fovs[0]);
        assert!((fovs[3] - 16.1).abs() < 1.5, "85mm vertical fov {}", fovs[3]);
        let mut cam = Camera::default();
        cam.set_lens(50.0);
        assert!((cam.lens_mm - 50.0).abs() < 1e-6);
        assert!((cam.fov_degrees - lens_fov_degrees(50.0)).abs() < 1e-4);
    }

    #[test]
    fn camera_path_smooth_and_clamped() {
        let path = CameraPath::new(vec![
            CameraKey { time: 0.0, position: Vec3::new(0.0, 6.0, 16.0),
                        target: Vec3::new(0.0, 2.0, -4.0), lens_mm: 24.0 },
            CameraKey { time: 2.0, position: Vec3::new(-5.0, 2.2, 8.0),
                        target: Vec3::new(-1.5, 1.9, 0.0), lens_mm: 35.0 },
            CameraKey { time: 4.0, position: Vec3::new(0.0, 1.9, 6.2),
                        target: Vec3::new(0.0, 1.9, 0.0), lens_mm: 85.0 },
        ]);
        assert_eq!(path.duration(), 4.0);
        let start = path.sample(-1.0).unwrap();
        assert_eq!(start.position, Vec3::new(0.0, 6.0, 16.0));
        let end = path.sample(99.0).unwrap();
        assert!((end.lens_mm - 85.0).abs() < 1e-4);
        // Continuity: small time steps move the camera only a little.
        let mut prev = path.sample(0.0).unwrap().position;
        for i in 1..=80 {
            let pos = path.sample(i as f32 * 0.05).unwrap().position;
            assert!((pos - prev).length() < 0.85, "pop at step {i}");
            prev = pos;
        }
        // Mid-move lens interpolates between presets.
        let mid = path.sample(3.0).unwrap();
        assert!(mid.lens_mm > 35.0 && mid.lens_mm < 85.0);
    }

    #[test]
    fn shake_deterministic_and_decays() {
        assert_eq!(shake_offset(1.0, 2.0, 0.2, 7), Vec3::ZERO, "before impact");
        let a = shake_offset(2.05, 2.0, 0.2, 7);
        assert_eq!(a, shake_offset(2.05, 2.0, 0.2, 7), "deterministic");
        assert!(a.length() > 0.02, "impact shake visible: {a:?}");
        let late = shake_offset(4.0, 2.0, 0.2, 7);
        assert!(late.length() < a.length() * 0.1, "decays: {late:?}");
        assert_ne!(handheld_offset(1.0, 0.05, 3), handheld_offset(2.0, 0.05, 3));
        assert_eq!(handheld_offset(1.0, 0.05, 3), handheld_offset(1.0, 0.05, 3));
    }
    #[test]
    fn shot_paths_ease_and_validate() {
        // Static = legacy framing exactly, any u.
        let st = ShotSpec::new("static", None).unwrap();
        for u in [0.0, 0.5, 1.0] {
            let s = st.sample(u, 0.3, 9.5, 0.55, 1.6);
            assert_eq!((s.angle, s.radius, s.height, s.target_y),
                       (0.3, 9.5, 0.55, 1.6));
            assert_eq!(s.lens_scale, 1.0);
        }
        // Dolly pushes in eased: starts at base, ends closer,
        // midpoint moves less than linear (smootherstep).
        let dolly = ShotSpec::new("dolly", None).unwrap();
        assert_eq!(dolly.sample(0.0, 0.0, 10.0, 0.55, 1.6).radius, 10.0);
        let mid = dolly.sample(0.25, 0.0, 10.0, 0.55, 1.6).radius;
        let end = dolly.sample(1.0, 0.0, 10.0, 0.55, 1.6).radius;
        assert!((end - 5.5).abs() < 1e-4, "dolly end {end}");
        assert!(mid > 10.0 - 4.5 * 0.25, "eased start {mid}");
        // Pull back is a negative dolly.
        let pull = ShotSpec::new("pull_back", None).unwrap();
        assert!(pull.sample(1.0, 0.0, 10.0, 0.55, 1.6).radius > 10.0);
        // Orbit sweeps the authored degrees.
        let orbit = ShotSpec::new("orbit", Some(90.0)).unwrap();
        let s = orbit.sample(1.0, 0.0, 9.0, 0.55, 1.6);
        assert!((s.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert_eq!(ShotSpec::new("orbit", None).unwrap().amount, 35.0);
        // Low angle: camera below target, wide lens.
        let low = ShotSpec::new("low_angle", None).unwrap()
            .sample(1.0, 0.0, 9.5, 0.55, 1.6);
        assert!(low.height < 0.0 && low.target_y > 1.6);
        assert!(low.lens_scale < 1.0);
        // Close-up: much closer, face target, telephoto, DOF.
        let cu = ShotSpec::new("close_up", None).unwrap()
            .sample(1.0, 0.0, 9.5, 0.55, 1.6);
        assert!(cu.radius < 5.0 && cu.target_y > 2.0);
        assert!(cu.lens_scale > 1.2 && cu.aperture_boost > 0.2);
        // Crane rises from low to high reveal.
        let crane = ShotSpec::new("crane", None).unwrap();
        assert!(crane.sample(0.0, 0.0, 9.5, 0.55, 1.6).height < 0.0);
        assert!(crane.sample(1.0, 0.0, 9.5, 0.55, 1.6).height > 2.5);
        // Validation.
        assert!(ShotSpec::new("zoom", None).is_err());
        assert!(ShotSpec::new("dolly", Some(3.0)).is_err());
        assert!(ShotSpec::new("orbit", Some(200.0)).is_err());
        assert!(ShotSpec::new("close_up", Some(-1.0)).is_err());
    }

    #[test]
    fn transitions_grade_letterbox_blur_math() {
        let cut = TransitionSpec::default();
        assert_eq!(transition_brightness(cut, None, 0.0, 3.0), 1.0);
        let fade = TransitionSpec::new("fade", Some(0.5)).unwrap();
        assert_eq!(transition_brightness(fade, None, 0.0, 3.0), 0.0);
        assert_eq!(transition_brightness(fade, None, 0.5, 3.0), 1.0);
        let mid = transition_brightness(fade, None, 0.25, 3.0);
        assert!(mid > 0.3 && mid < 0.7, "fade mid {mid}");
        // Dip: tail of this segment darkens to black on the cut,
        // head of the next ramps back up.
        let dip = TransitionSpec::new("dip", Some(0.4)).unwrap();
        assert_eq!(transition_brightness(cut, Some(dip), 3.0, 3.0), 0.0);
        assert_eq!(transition_brightness(cut, Some(dip), 2.6, 3.0), 1.0);
        assert_eq!(transition_brightness(dip, None, 0.0, 3.0), 0.0);
        assert!(TransitionSpec::new("wipe", None).is_err());
        assert!(TransitionSpec::new("fade", Some(0.0)).is_err());
        assert!(TransitionSpec::new("fade", Some(4.0)).is_err());
        // Grade: strength 0 identity; noir desaturates; rich
        // saturates; vignette darkens corners not center.
        let p = [200u8, 60, 40];
        assert_eq!(GradeSpec::new("rich", Some(0.0)).unwrap()
            .apply_pixel(p, 0.5, 0.5, 1), p);
        let noir = GradeSpec::new("noir", None).unwrap()
            .apply_pixel(p, 0.5, 0.5, 1);
        assert!((noir[0] as i32 - noir[2] as i32).abs() < 24,
            "noir near grey {noir:?}");
        let rich = GradeSpec::new("rich", None).unwrap()
            .apply_pixel(p, 0.5, 0.5, 1);
        assert!(rich[0] >= p[0] && rich[2] <= p[2], "rich {rich:?}");
        let bb = GradeSpec::new("blockbuster", None).unwrap();
        let center = bb.apply_pixel([160, 160, 160], 0.5, 0.5, 1);
        let corner = bb.apply_pixel([160, 160, 160], 0.0, 0.0, 1);
        assert!(corner[0] < center[0], "vignette {corner:?} {center:?}");
        assert!(GradeSpec::new("sepia", None).is_err());
        assert!(GradeSpec::new("rich", Some(2.0)).is_err());
        // Letterbox: scope bars in 16:9, none when off/matching.
        assert_eq!(letterbox_bars(960, 540, 0.0), (0, 0));
        let (bx, by) = letterbox_bars(960, 540, 2.39);
        assert_eq!(bx, 0);
        assert!(by > 60 && by < 80, "scope bars {by}");
        assert_eq!(letterbox_bars(960, 540, 16.0 / 9.0), (0, 0));
        assert!(letterbox_bars(540, 960, 2.39).1 > 300);
        // Motion blur sample times: off = [t]; on = centered,
        // ascending, clamped to the movie.
        let mut cine = CinematicSettings::default();
        assert_eq!(cine.sample_times(2.0, 0.1, 10.0), vec![2.0]);
        cine.motion_blur_samples = 4;
        cine.motion_blur_shutter = 0.5;
        let times = cine.sample_times(2.0, 0.1, 10.0);
        assert_eq!(times.len(), 4);
        assert!((times[0] - 1.975).abs() < 1e-5);
        assert!((times[3] - 2.025).abs() < 1e-5);
        assert!(times.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(cine.sample_times(0.0, 0.1, 10.0)[0], 0.0);
        cine.motion_blur_samples = 9;
        assert!(cine.validate().is_err());
    }

}
