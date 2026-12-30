//! Facial blendshape engine (Killer 3.0 character engine).
//!
//! Two layers:
//! 1. `MorphMesh` — true per-vertex morph targets with weighted
//!    interpolation (geometry-level blendshapes for sculpted meshes).
//! 2. `FacialController` — named channels (blink/smile/frown/
//!    brow_raise/brow_angry/jaw_open/cheek_raise) + gaze, applied to
//!    a character's facial parts relative to rest pose. Channels
//!    blend linearly, so expressions interpolate smoothly and can be
//!    mixed (e.g. smile 0.6 + brow_raise 0.4) or animated over time.

use std::collections::HashMap;
use crate::math::{Quat, Vec3};
use crate::scene::Node;

pub const CHANNELS: [&str; 7] = [
    "blink", "smile", "frown", "brow_raise", "brow_angry", "jaw_open", "cheek_raise",
];
pub const EXPRESSIONS: [&str; 8] = [
    "happy", "determined", "surprised", "laugh", "sad", "angry", "shocked", "smirk",
];

/// Per-vertex morph targets over a base mesh.
#[derive(Clone, Debug, Default)]
pub struct MorphMesh {
    pub base: Vec<Vec3>,
    pub targets: Vec<(String, Vec<Vec3>)>, // name, per-vertex deltas
}
impl MorphMesh {
    pub fn new(base: Vec<Vec3>) -> Self { Self { base, targets: Vec::new() } }
    pub fn add_target(&mut self, name: &str, deltas: Vec<Vec3>) -> Result<(), String> {
        if deltas.len() != self.base.len() {
            return Err(format!("morph '{name}': {} deltas for {} vertices", deltas.len(), self.base.len()));
        }
        self.targets.push((name.into(), deltas));
        Ok(())
    }
    /// Weighted blend: base + sum(weight_i * delta_i).
    pub fn evaluate(&self, weights: &HashMap<String, f32>) -> Vec<Vec3> {
        let mut out = self.base.clone();
        for (name, deltas) in &self.targets {
            let w = weights.get(name).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
            if w == 0.0 { continue; }
            for (p, d) in out.iter_mut().zip(deltas) { *p = *p + *d * w; }
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FacialController {
    pub weights: HashMap<String, f32>,
    /// Gaze direction, -1..1 each axis (pupils/iris follow).
    pub gaze: (f32, f32),
}
impl FacialController {
    pub fn set(&mut self, channel: &str, weight: f32) -> Result<(), String> {
        if !CHANNELS.contains(&channel) {
            return Err(format!("unknown blendshape channel '{channel}' (have {})", CHANNELS.join(", ")));
        }
        self.weights.insert(channel.into(), weight.clamp(0.0, 1.0));
        Ok(())
    }
    pub fn get(&self, channel: &str) -> f32 { self.weights.get(channel).copied().unwrap_or(0.0) }
    pub fn set_gaze(&mut self, x: f32, y: f32) {
        self.gaze = (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0));
    }
    /// Look at a world-space point from the head position.
    pub fn look_at(&mut self, head: Vec3, target: Vec3) {
        let d = target - head;
        let len = d.length().max(1e-6);
        self.set_gaze(d.x / len * 1.6, d.y / len * 1.6);
    }
    /// Eight expression presets as channel weights (identity kept:
    /// only facial parts move, body/grapes untouched).
    pub fn set_expression(&mut self, name: &str) -> Result<(), String> {
        let preset: &[(&str, f32)] = match name {
            "happy" => &[("smile", 0.85), ("cheek_raise", 0.6), ("blink", 0.15)],
            "determined" => &[("brow_angry", 0.75), ("frown", 0.25)],
            "surprised" => &[("brow_raise", 0.9), ("jaw_open", 0.55)],
            "laugh" => &[("smile", 1.0), ("jaw_open", 0.7), ("cheek_raise", 0.9), ("blink", 0.55)],
            "sad" => &[("frown", 0.9), ("brow_raise", 0.45), ("blink", 0.25)],
            "angry" => &[("brow_angry", 1.0), ("frown", 0.6), ("jaw_open", 0.2)],
            "shocked" => &[("brow_raise", 1.0), ("jaw_open", 1.0), ("blink", 0.0)],
            "smirk" => &[("smile", 0.45), ("brow_raise", 0.35), ("cheek_raise", 0.3)],
            "battle" => &[("brow_angry", 0.9), ("jaw_open", 0.35)],
            "neutral" => &[],
            other => return Err(format!("unknown expression '{other}'")),
        };
        self.weights.clear();
        for (ch, w) in preset { self.weights.insert(ch.to_string(), *w); }
        Ok(())
    }
    /// Interpolate toward another controller (expression transitions
    /// never pop: weights and gaze lerp).
    pub fn lerp(&self, other: &FacialController, t: f32) -> FacialController {
        let t = t.clamp(0.0, 1.0);
        let mut out = FacialController::default();
        for ch in CHANNELS {
            let w = self.get(ch) + (other.get(ch) - self.get(ch)) * t;
            if w > 0.001 { out.weights.insert(ch.into(), w); }
        }
        out.gaze = (self.gaze.0 + (other.gaze.0 - self.gaze.0) * t,
                    self.gaze.1 + (other.gaze.1 - self.gaze.1) * t);
        out
    }

    /// Apply to facial parts under `root`, from rest transforms.
    /// Missing parts are skipped (works for any fruit character that
    /// names its parts LeftLid/Mouth/... as Grape 2.0 does).
    pub fn apply(&self, root: &mut Node, rest: &[(String, Vec3, Quat, Vec3)]) {
        // PHASE 2: offsets were authored at fruit-hero face
        // scale (eye spacing ~0.72). Scale them by the actual
        // eye spacing so human faces (spacing ~0.15) blink and
        // smile in proportion instead of exploding.
        let eye_dx = match (rest.iter().find(|(n,_,_,_)| n=="LeftEye"),
                            rest.iter().find(|(n,_,_,_)| n=="RightEye")) {
            (Some(a), Some(b)) => (a.1.x - b.1.x).abs(),
            _ => 0.72,
        };
        let fs = (eye_dx / 0.72).clamp(0.12, 1.25);
        // (part, offset, scale multiplier, z-rotation) accumulated.
        let mut delta: HashMap<&str, (Vec3, Vec3, f32)> = HashMap::new();
        let mut add = |part: &'static str, off: Vec3, scale: Vec3, rz: f32| {
            let e = delta.entry(part).or_insert((Vec3::ZERO, Vec3::ONE, 0.0));
            e.0 = e.0 + off * fs;
            e.1 = Vec3::new(e.1.x * scale.x, e.1.y * scale.y, e.1.z * scale.z);
            e.2 += rz;
        };
        let (blink, smile, frown) = (self.get("blink"), self.get("smile"), self.get("frown"));
        let (brow_up, brow_angry) = (self.get("brow_raise"), self.get("brow_angry"));
        let (jaw, cheek) = (self.get("jaw_open"), self.get("cheek_raise"));
        for side in ["Left", "Right"] {
            let lid: &'static str = if side == "Left" { "LeftLid" } else { "RightLid" };
            let brow: &'static str = if side == "Left" { "LeftBrow" } else { "RightBrow" };
            let cheek_part: &'static str = if side == "Left" { "LeftCheek" } else { "RightCheek" };
            let sign = if side == "Left" { 1.0 } else { -1.0 };
            // Blink: lid slides down and thickens to cover the eye.
            add(lid, Vec3::new(0.0, -0.20 * blink, 0.0), Vec3::new(1.0, 1.0 + 1.9 * blink, 1.0), 0.0);
            // Lid-less characters (TitanX) blink by squashing the
            // eye/iris/pupil vertically toward a closed line (A3).
            let squash = Vec3::new(1.0, (1.0 - 0.88 * blink).max(0.06), 1.0);
            for part in [if side == "Left" { "LeftEye" } else { "RightEye" },
                         if side == "Left" { "LeftIris" } else { "RightIris" },
                         if side == "Left" { "LeftPupil" } else { "RightPupil" }] {
                add(part, Vec3::ZERO, squash, 0.0);
            }
            // Brows: raise lifts + tilts out; angry lowers + tilts in.
            add(brow, Vec3::new(0.0, 0.13 * brow_up - 0.07 * brow_angry, 0.0),
                Vec3::ONE, sign * (0.55 * brow_angry - 0.30 * brow_up));
            add(cheek_part, Vec3::new(0.0, 0.09 * cheek, 0.0),
                Vec3::new(1.0 + 0.25 * cheek, 1.0 + 0.25 * cheek, 1.0), 0.0);
            // Gaze: iris/pupil/shine follow, clamped inside the eye.
            let (gx, gy) = (self.gaze.0 * 0.075, self.gaze.1 * 0.09);
            for part in [if side == "Left" { "LeftIris" } else { "RightIris" },
                         if side == "Left" { "LeftPupil" } else { "RightPupil" },
                         if side == "Left" { "LeftEyeShine" } else { "RightEyeShine" }] {
                add(part, Vec3::new(gx, gy, 0.0), Vec3::ONE, 0.0);
            }
        }
        // Mouth: smile widens, frown narrows/drops, jaw opens.
        add("Mouth", Vec3::new(0.0, -0.05 * jaw - 0.04 * frown + 0.02 * smile, 0.0),
            Vec3::new(1.0 + 0.38 * smile - 0.28 * frown - 0.15 * jaw,
                      1.0 + 0.25 * smile - 0.30 * frown + 0.95 * jaw, 1.0), 0.0);
        add("UpperLip", Vec3::new(0.0, 0.05 * smile - 0.03 * frown + 0.04 * jaw, 0.0),
            Vec3::new(1.0 + 0.25 * smile - 0.15 * frown, 1.0, 1.0), 0.0);
        // Teeth widen with smile (grin reads even without a Mouth
        // part, e.g. TitanX's carved grin) and drop with jaw (A3).
        add("Teeth", Vec3::new(0.0, -0.06 * jaw + 0.02 * smile, 0.0),
            Vec3::new(1.0 + 0.30 * smile - 0.10 * frown,
                      1.0 + 0.35 * jaw, 1.0), 0.0);
        add("Tongue", Vec3::new(0.0, -0.10 * jaw, 0.0),
            Vec3::new(1.0, 1.0 + 0.4 * jaw, 1.0), 0.0);
        // PHASE 2 human face parts: lashes follow blink,
        // smile arcs + lips + mustache follow smile/jaw,
        // beard/chin drop with jaw, cheeks already handled.
        for side in ["Left", "Right"] {
            let sign = if side == "Left" { 1.0 } else { -1.0 };
            let lash: &'static str = if side == "Left" { "LeftLash" } else { "RightLash" };
            add(lash, Vec3::new(0.0, -0.16 * blink + 0.02 * cheek, 0.0),
                Vec3::new(1.0, 1.0 - 0.35 * blink, 1.0), 0.0);
            let lower: &'static str = if side == "Left" { "LeftLowerLid" } else { "RightLowerLid" };
            add(lower, Vec3::new(0.0, 0.05 * cheek + 0.03 * blink, 0.0),
                Vec3::ONE, 0.0);
            let mus: &'static str = if side == "Left" { "MustacheL" } else { "MustacheR" };
            add(mus, Vec3::new(sign * 0.03 * smile, 0.035 * smile - 0.05 * jaw, 0.0),
                Vec3::new(1.0 + 0.12 * smile, 1.0, 1.0), sign * 0.10 * smile);
        }
        add("Mustache", Vec3::new(0.0, 0.035 * smile - 0.05 * jaw, 0.0),
            Vec3::new(1.0 + 0.14 * smile, 1.0, 1.0), 0.0);
        for part in ["Smile0", "Smile1", "Smile2", "Lip0", "Lip1", "Lip2"] {
            add(part, Vec3::new(0.0, 0.03 * smile - 0.06 * jaw - 0.03 * frown, 0.0),
                Vec3::new(1.0 + 0.30 * smile - 0.18 * frown,
                          1.0 + 0.55 * jaw, 1.0), 0.0);
        }
        add("Lips", Vec3::new(0.0, 0.02 * smile - 0.045 * jaw, 0.0),
            Vec3::new(1.0 + 0.22 * smile - 0.14 * frown,
                      1.0 + 0.30 * jaw - 0.15 * smile, 1.0), 0.0);
        add("LowerLip", Vec3::new(0.0, -0.09 * jaw, 0.0),
            Vec3::new(1.0 + 0.15 * smile, 1.0 + 0.3 * jaw, 1.0), 0.0);
        add("Beard", Vec3::new(0.0, -0.10 * jaw, 0.0),
            Vec3::new(1.0, 1.0 + 0.06 * jaw, 1.0), 0.0);
        add("BeardChin", Vec3::new(0.0, -0.12 * jaw, 0.0), Vec3::ONE, 0.0);
        for (part, (off, scale, rz)) in delta {
            if off == Vec3::ZERO && scale == Vec3::ONE && rz == 0.0 { continue; }
            let Some((_, rest_pos, rest_rot, rest_scale)) =
                rest.iter().find(|(n, _, _, _)| n == part) else { continue };
            if let Some(node) = root.find_mut(part) {
                node.transform.position = *rest_pos + off;
                node.transform.rotation = Quat::from_euler(0.0, 0.0, rz) * *rest_rot;
                node.transform.scale = Vec3::new(
                    rest_scale.x * scale.x, rest_scale.y * scale.y, rest_scale.z * scale.z);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::capture_rest;
    use crate::scene::{Color, Material, Mesh};

    fn face() -> Node {
        let mut root = Node::new("Hero");
        for (name, pos) in [("LeftLid", Vec3::new(-0.36, 0.20, 0.58)),
                            ("RightLid", Vec3::new(0.36, 0.20, 0.58)),
                            ("LeftBrow", Vec3::new(-0.36, 0.34, 0.66)),
                            ("RightBrow", Vec3::new(0.36, 0.34, 0.66)),
                            ("LeftPupil", Vec3::new(-0.36, 0.0, 0.90)),
                            ("RightPupil", Vec3::new(0.36, 0.0, 0.90)),
                            ("Mouth", Vec3::new(0.0, -0.72, 0.62)),
                            ("LeftCheek", Vec3::new(-0.63, -0.38, 0.52)),
                            ("RightCheek", Vec3::new(0.63, -0.38, 0.52))] {
            root.children.push(Node::new(name)
                .with_mesh(Mesh::sphere(0.15, 12, 8), Material::matte(Color::rgb(1.0,1.0,1.0)))
                .at(pos));
        }
        root
    }

    #[test]
    fn morph_targets_interpolate() {
        let mut m = MorphMesh::new(vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)]);
        m.add_target("smile", vec![Vec3::new(0.0, 0.5, 0.0), Vec3::ZERO]).unwrap();
        assert!(m.add_target("bad", vec![Vec3::ZERO]).is_err());
        let half = m.evaluate(&HashMap::from([("smile".into(), 0.5)]));
        assert!((half[0].y - 0.25).abs() < 1e-6);
        let full = m.evaluate(&HashMap::from([("smile".into(), 1.0)]));
        assert!((full[0].y - 0.5).abs() < 1e-6);
    }

    #[test]
    fn eight_expressions_and_channels() {
        for name in EXPRESSIONS {
            let mut f = FacialController::default();
            f.set_expression(name).unwrap();
            assert!(!f.weights.is_empty(), "{name}");
        }
        let mut f = FacialController::default();
        assert!(f.set("nope", 1.0).is_err());
        assert!(f.set_expression("nope").is_err());
        // Blink closes lids; smile widens mouth; gaze moves pupils.
        let mut hero = face(); let rest = capture_rest(&hero);
        f.set("blink", 1.0).unwrap(); f.set("smile", 1.0).unwrap(); f.set_gaze(1.0, 0.5);
        f.apply(&mut hero, &rest);
        assert!(hero.find("LeftLid").unwrap().transform.position.y < 0.05);
        assert!(hero.find("LeftLid").unwrap().transform.scale.y > 2.0);
        assert!(hero.find("Mouth").unwrap().transform.scale.x > 1.3);
        assert!(hero.find("LeftPupil").unwrap().transform.position.x > -0.30);
        // Re-applying from rest does not accumulate.
        f.apply(&mut hero, &rest);
        assert!(hero.find("LeftLid").unwrap().transform.position.y > -0.01);
        // Expression lerp is smooth (no pop at midpoint).
        let (mut a, mut b) = (FacialController::default(), FacialController::default());
        a.set_expression("happy").unwrap(); b.set_expression("angry").unwrap();
        let mid = a.lerp(&b, 0.5);
        assert!(mid.get("smile") > 0.3 && mid.get("brow_angry") > 0.3);
    }
}

// ---- K Studios Facial phase 1 extension: lip-sync + auto blink ----
// Viseme track from dialogue text: each character maps to a mouth
// shape (jaw_open / smile weights), keyframed over the line's
// duration and sampled smoothly. Deterministic, no audio needed;
// when audio exists, pass its duration and the same track syncs.

/// Mouth shapes (visemes) as (jaw_open, smile) weights.
pub fn viseme_for(ch: char) -> (f32, f32) {
    match ch.to_ascii_lowercase() {
        'a' => (0.95, 0.25), 'e' => (0.45, 0.75), 'i' => (0.30, 0.85),
        'o' => (0.80, 0.05), 'u' => (0.55, 0.10),
        'm' | 'b' | 'p' => (0.02, 0.10),           // lips closed
        'f' | 'v' => (0.18, 0.30),
        's' | 'z' | 'c' => (0.22, 0.55),
        'w' => (0.50, 0.05), 'r' | 'l' => (0.40, 0.35),
        ' ' | '.' | ',' | '!' | '?' => (0.05, 0.20), // pause
        _ => (0.38, 0.30),
    }
}

#[derive(Clone, Debug)]
pub struct LipSyncTrack {
    pub keys: Vec<(f32, f32, f32)>, // time, jaw_open, smile
    pub duration: f32,
}
impl LipSyncTrack {
    /// Build from a dialogue line spoken over `duration` seconds.
    pub fn from_text(text: &str, duration: f32) -> LipSyncTrack {
        let chars: Vec<char> = text.chars().collect();
        let duration = duration.max(0.1);
        let mut keys = vec![(0.0, 0.05, 0.2)];
        if !chars.is_empty() {
            let step = duration / chars.len() as f32;
            for (i, ch) in chars.iter().enumerate() {
                let (jaw, smile) = viseme_for(*ch);
                keys.push(((i as f32 + 0.5) * step, jaw, smile));
            }
        }
        keys.push((duration, 0.05, 0.25));
        LipSyncTrack { keys, duration }
    }
    /// Smooth sample: (jaw_open, smile) at time t.
    pub fn sample(&self, t: f32) -> (f32, f32) {
        let t = t.clamp(0.0, self.duration);
        for w in self.keys.windows(2) {
            let (t0, j0, s0) = w[0];
            let (t1, j1, s1) = w[1];
            if t >= t0 && t <= t1 {
                let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
                let f = f * f * (3.0 - 2.0 * f);
                return (j0 + (j1 - j0) * f, s0 + (s1 - s0) * f);
            }
        }
        (0.05, 0.25)
    }
    /// Apply onto a controller (keeps expression, adds mouth).
    pub fn apply(&self, face: &mut FacialController, t: f32) {
        let (jaw, smile) = self.sample(t);
        face.weights.insert("jaw_open".into(), jaw);
        let base_smile = face.get("smile");
        face.weights.insert("smile".into(), base_smile.max(smile * 0.8));
    }
}

/// Automatic blinking: deterministic blink weight at time t
/// (blink every ~3.2s, 0.18s close-open). Characters feel alive.
pub fn auto_blink(t: f32) -> f32 { blink_weight(t, 3.2, 0.18, 1.0) }

/// Parameterized auto-blink (roadmap A3, hero.blink in Killer):
/// one close-open sine pulse of `duration` seconds at the start of
/// every `period`, scaled by `depth`. Sampled on global movie time
/// by the caller, so phase is continuous across segment crossfades
/// and never resets at a boundary. Periodic and deterministic.
pub fn blink_weight(t: f32, period: f32, duration: f32, depth: f32) -> f32 {
    if period <= 0.01 || duration <= 0.001 || depth <= 0.0 { return 0.0; }
    let phase = t.rem_euclid(period);
    if phase < duration {
        (phase / duration * std::f32::consts::PI).sin() * depth
    } else { 0.0 }
}

/// One expression preset as a standalone controller, scaled by
/// `weight` (roadmap A3 face keys). Unknown names are an error.
pub fn expression_controller(name: &str, weight: f32)
    -> Result<FacialController, String>
{
    let mut face = FacialController::default();
    face.set_expression(name)?;
    for w in face.weights.values_mut() { *w *= weight; }
    Ok(face)
}

/// Sample authored face keys (roadmap A3) at clip-local time `t`.
/// Keys are full-face poses sorted by time; between keys the pose
/// interpolates with the original smoothstep ease (never pops),
/// before the first key it blends in from the character's static
/// base expression, and after the last key it holds. No keys for
/// the clip = the base expression, exactly as before A3.
pub fn sample_face_keys(keys: &[(f32, FacialController)],
                        base: &FacialController, t: f32) -> FacialController {
    if keys.is_empty() { return base.clone(); }
    let ease = |u: f32| { let u = u.clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) };
    let (first_t, first) = &keys[0];
    if t < *first_t {
        if *first_t <= 0.001 { return first.clone(); }
        return base.lerp(first, ease(t / first_t));
    }
    for w in keys.windows(2) {
        let (t0, a) = &w[0];
        let (t1, b) = &w[1];
        if t >= *t0 && t <= *t1 {
            let u = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
            return a.lerp(b, ease(u));
        }
    }
    keys[keys.len() - 1].1.clone()
}

/// Gaze saccades: small deterministic eye darts (seeded by time
/// bucket) so eyes never stare frozen.
pub fn gaze_saccade(t: f32, seed: u64) -> (f32, f32) {
    let bucket = (t / 0.9).floor() as u64;
    let mut h = seed ^ bucket.wrapping_mul(0x9E3779B97F4A7C15);
    h ^= h >> 29; h = h.wrapping_mul(0xBF58476D1CE4E5B9); h ^= h >> 32;
    let x = ((h & 0xffff) as f32 / 65535.0) * 0.7 - 0.35;
    let y = (((h >> 16) & 0xffff) as f32 / 65535.0) * 0.4 - 0.2;
    (x, y)
}

#[cfg(test)]
mod lipsync_tests {
    use super::*;

    #[test]
    fn lip_sync_opens_for_vowels_closes_for_m() {
        let track = LipSyncTrack::from_text("mama", 1.0);
        // 'm' at ~0.125s closed, 'a' at ~0.375s open.
        assert!(track.sample(0.125).0 < 0.25, "{}", track.sample(0.125).0);
        assert!(track.sample(0.375).0 > 0.6, "{}", track.sample(0.375).0);
        let mut face = FacialController::default();
        face.set_expression("happy").unwrap();
        track.apply(&mut face, 0.375);
        assert!(face.get("jaw_open") > 0.6 && face.get("smile") > 0.5);
        // Empty line is safe.
        assert!(LipSyncTrack::from_text("", 1.0).sample(0.5).0 < 0.2);
    }

    #[test]
    fn blink_and_saccade_are_alive_and_bounded() {
        assert!(auto_blink(0.09) > 0.9);
        assert_eq!(auto_blink(1.5), 0.0);
        assert!(auto_blink(3.29) > 0.9); // next cycle
        for t in [0.0, 0.9, 1.8, 5.0] {
            let (x, y) = gaze_saccade(t, 42);
            assert!(x.abs() <= 0.36 && y.abs() <= 0.21);
        }
        assert_eq!(gaze_saccade(0.1, 7), gaze_saccade(0.8, 7)); // stable in bucket
    }

    #[test]
    fn face_keys_interpolate_and_blink_is_periodic() {
        // A3: determined -> happy over a clip, eased, no pop.
        let keys = vec![
            (0.0, expression_controller("determined", 1.0).unwrap()),
            (2.0, expression_controller("happy", 1.0).unwrap()),
        ];
        let base = FacialController::default();
        let start = sample_face_keys(&keys, &base, 0.0);
        assert!(start.get("brow_angry") > 0.7 && start.get("smile") < 0.01);
        let mid = sample_face_keys(&keys, &base, 1.0);
        assert!(mid.get("brow_angry") > 0.3 && mid.get("smile") > 0.3,
            "midpoint blends both: {mid:?}");
        let end = sample_face_keys(&keys, &base, 5.0); // holds last
        assert!(end.get("smile") > 0.8 && end.get("brow_angry") < 0.01);
        // Continuity: small time steps never jump.
        let mut prev = sample_face_keys(&keys, &base, 0.0);
        for i in 1..=40 {
            let cur = sample_face_keys(&keys, &base, i as f32 * 0.05);
            for ch in CHANNELS {
                assert!((cur.get(ch) - prev.get(ch)).abs() < 0.08,
                    "{ch} pops at step {i}");
            }
            prev = cur;
        }
        // Weight scales the preset; unknown expression errors.
        let half = expression_controller("angry", 0.5).unwrap();
        assert!((half.get("brow_angry") - 0.5).abs() < 1e-6);
        assert!(expression_controller("nope", 1.0).is_err());
        // Before the first key: blends in from the static base.
        let late = vec![(2.0, expression_controller("happy", 1.0).unwrap())];
        assert!(sample_face_keys(&late, &base, 0.0).get("smile") < 0.01);
        assert!(sample_face_keys(&late, &base, 1.0).get("smile") > 0.3);
        // No keys = base unchanged (pre-A3 behavior).
        assert_eq!(sample_face_keys(&[], &base, 1.0), base);
        // Blink: periodic on global time, depth scales, off = 0.
        assert!(blink_weight(0.09, 3.4, 0.18, 1.0) > 0.99);
        assert_eq!(blink_weight(1.5, 3.4, 0.18, 1.0), 0.0);
        assert!((blink_weight(3.49, 3.4, 0.18, 1.0)
                 - blink_weight(0.09, 3.4, 0.18, 1.0)).abs() < 1e-5);
        assert!((blink_weight(0.09, 3.4, 0.18, 0.5) - 0.5).abs() < 0.01);
        assert_eq!(blink_weight(0.09, 3.4, 0.18, 0.0), 0.0);
        assert_eq!(auto_blink(0.09), blink_weight(0.09, 3.2, 0.18, 1.0));
    }
}
