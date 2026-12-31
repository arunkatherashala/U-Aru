//! Animation clips: keyframed node poses sampled over time.
//! A clip poses named nodes (Body, LeftArm, ...) relative to rest pose.
//! v0.3 grows this into a full timeline/motion system with blending.

use crate::math::{Quat, Vec3};
use crate::scene::Node;

/// Easing curve for the segment *arriving* at a key (roadmap A1).
/// `Smooth` is the original fixed smoothstep and stays the default,
/// so existing clips sample byte-identically when no ease is authored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ease {
    #[default]
    Smooth,
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    /// Anticipation: pulls back past the start before moving.
    BackIn,
    /// Overshoot: passes the target, then settles back onto it.
    BackOut,
    Bounce,
}

impl Ease {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().replace([' ', '-'], "_").as_str() {
            "smooth" | "smoothstep" => Some(Self::Smooth),
            "linear" => Some(Self::Linear),
            "ease_in" => Some(Self::EaseIn),
            "ease_out" => Some(Self::EaseOut),
            "ease_in_out" => Some(Self::EaseInOut),
            "back_in" | "anticipation" => Some(Self::BackIn),
            "back_out" | "overshoot" => Some(Self::BackOut),
            "bounce" => Some(Self::Bounce),
            _ => None,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Self::Smooth => "smooth",
            Self::Linear => "linear",
            Self::EaseIn => "ease_in",
            Self::EaseOut => "ease_out",
            Self::EaseInOut => "ease_in_out",
            Self::BackIn => "back_in",
            Self::BackOut => "back_out",
            Self::Bounce => "bounce",
        }
    }
    /// Map segment progress `u` (0..=1) to eased progress. Endpoints
    /// are exact (0 -> 0, 1 -> 1) for every curve; BackIn dips below
    /// 0 and BackOut rises above 1 mid-segment by design.
    pub fn apply(&self, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        match self {
            Self::Smooth => u * u * (3.0 - 2.0 * u),
            Self::Linear => u,
            Self::EaseIn => u * u * u,
            Self::EaseOut => 1.0 - (1.0 - u).powi(3),
            Self::EaseInOut => {
                if u < 0.5 { 4.0 * u * u * u } else { 1.0 - (-2.0 * u + 2.0).powi(3) / 2.0 }
            }
            Self::BackIn => {
                const C1: f32 = 1.70158;
                const C3: f32 = C1 + 1.0;
                C3 * u * u * u - C1 * u * u
            }
            Self::BackOut => {
                const C1: f32 = 1.70158;
                const C3: f32 = C1 + 1.0;
                let v = u - 1.0;
                1.0 + C3 * v * v * v + C1 * v * v
            }
            Self::Bounce => {
                const N1: f32 = 7.5625;
                const D1: f32 = 2.75;
                if u < 1.0 / D1 {
                    N1 * u * u
                } else if u < 2.0 / D1 {
                    let v = u - 1.5 / D1;
                    N1 * v * v + 0.75
                } else if u < 2.5 / D1 {
                    let v = u - 2.25 / D1;
                    N1 * v * v + 0.9375
                } else {
                    let v = u - 2.625 / D1;
                    N1 * v * v + 0.984375
                }
            }
        }
    }
}

/// Crossfade weight `elapsed` seconds into a `fade`-second segment
/// blend: smoothstep 0 -> 1, exact at both ends, 1 when fade <= 0
/// (today's hard cut).
pub fn crossfade_weight(elapsed: f32, fade: f32) -> f32 {
    if fade <= 0.0 {
        return 1.0;
    }
    Ease::Smooth.apply(elapsed / fade)
}

#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub time: f32,
    pub position: Vec3,
    /// Euler radians (x, y, z).
    pub rotation: Vec3,
    /// Scale multiplier relative to rest scale (energy effects grow /
    /// shrink: auras, portals, shockwaves, explosions). ONE = rest.
    pub scale: Vec3,
    /// Easing for the segment arriving at this key (A1).
    pub ease: Ease,
}

impl Key {
    pub fn new(time: f32, position: Vec3, rotation: Vec3) -> Self {
        Self { time, position, rotation, scale: Vec3::ONE, ease: Ease::Smooth }
    }
    pub fn scale_key(time: f32, sx: f32, sy: f32, sz: f32) -> Self {
        Self { time, position: Vec3::ZERO, rotation: Vec3::ZERO, scale: Vec3::new(sx, sy, sz), ease: Ease::Smooth }
    }
    pub fn pos(time: f32, x: f32, y: f32, z: f32) -> Self {
        Self { time, position: Vec3::new(x, y, z), rotation: Vec3::ZERO, scale: Vec3::ONE, ease: Ease::Smooth }
    }
    pub fn rot(time: f32, x: f32, y: f32, z: f32) -> Self {
        Self { time, position: Vec3::ZERO, rotation: Vec3::new(x, y, z), scale: Vec3::ONE, ease: Ease::Smooth }
    }
    pub fn with_ease(mut self, ease: Ease) -> Self {
        self.ease = ease;
        self
    }
}

#[derive(Clone, Debug)]
pub struct Track {
    pub node: String,
    pub keys: Vec<Key>,
}

impl Track {
    pub fn sample(&self, t: f32) -> (Vec3, Quat, Vec3) {
        if self.keys.is_empty() {
            return (Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
        }
        let first = self.keys.first().unwrap();
        let last = self.keys.last().unwrap();
        if t <= first.time {
            return (first.position, Quat::from_euler(first.rotation.x, first.rotation.y, first.rotation.z), first.scale);
        }
        if t >= last.time {
            return (last.position, Quat::from_euler(last.rotation.x, last.rotation.y, last.rotation.z), last.scale);
        }
        for pair in self.keys.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if t >= a.time && t <= b.time {
                let span = (b.time - a.time).max(1e-6);
                // Easing authored on the destination key (A1);
                // default Smooth = original smoothstep.
                let u = (t - a.time) / span;
                let e = b.ease.apply(u);
                let pos = a.position.lerp(b.position, e);
                let qa = Quat::from_euler(a.rotation.x, a.rotation.y, a.rotation.z);
                let qb = Quat::from_euler(b.rotation.x, b.rotation.y, b.rotation.z);
                return (pos, qa.slerp(qb, e), a.scale.lerp(b.scale, e));
            }
        }
        (Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)
    }
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<Track>,
}

/// Resolve a track/layer node name: exact part name first, then the
/// bone namespace (`bone:<name>`, roadmap A4) so `hero.key` can pose
/// a bone by its authored name while `hero.bone_key` tracks (stored
/// as `bone:<name>`) always hit the bone, never a same-named part.
fn find_track_node<'a>(root: &'a mut Node, name: &str) -> Option<&'a mut Node> {
    if root.find(name).is_some() {
        return root.find_mut(name);
    }
    root.find_mut(&crate::rig::bone_node_name(name))
}

fn rest_of(rest: &[(String, Vec3, Quat, Vec3)], name: &str) -> (Vec3, Quat, Vec3) {
    rest.iter()
        .find(|(n, _, _, _)| n == name)
        .or_else(|| rest.iter().find(|(n, _, _, _)| {
            *n == crate::rig::bone_node_name(name)
        }))
        .map(|(_, p, r, s)| (*p, *r, *s))
        .unwrap_or((Vec3::ZERO, Quat::IDENTITY, Vec3::ONE))
}

impl Clip {
    /// Applies the pose at time `t` (seconds, clamped) onto a character
    /// whose rest transforms were captured in `rest` (name -> (pos, rot)).
    pub fn apply(&self, root: &mut Node, rest: &[(String, Vec3, Quat, Vec3)], t: f32) {
        let t = t.clamp(0.0, self.duration);
        for track in &self.tracks {
            let (offset, rot, scale) = track.sample(t);
            if let Some(node) = find_track_node(root, &track.node) {
                let (rest_pos, rest_rot, rest_scale) = rest_of(rest, &track.node);
                node.transform.position = rest_pos + offset;
                node.transform.rotation = rot * rest_rot;
                node.transform.scale = Vec3::new(
                    rest_scale.x * scale.x,
                    rest_scale.y * scale.y,
                    rest_scale.z * scale.z,
                );
            }
        }
    }
}

/// Captures rest transforms for every named node (for clip application).
pub fn capture_rest(root: &Node) -> Vec<(String, Vec3, Quat, Vec3)> {
    let mut out = Vec::new();
    fn walk(node: &Node, out: &mut Vec<(String, Vec3, Quat, Vec3)>) {
        out.push((node.name.clone(), node.transform.position, node.transform.rotation, node.transform.scale));
        for child in &node.children {
            walk(child, out);
        }
    }
    walk(root, &mut out);
    out
}

fn track(node: &str, keys: Vec<Key>) -> Track {
    Track { node: node.to_string(), keys }
}

/// Built-in clip library. Friendly superhero action: no hitting anyone.
pub fn clip_library() -> Vec<Clip> {
    vec![
        Clip {
            name: "idle".into(),
            duration: 2.0,
            tracks: vec![
                track("Body", vec![Key::pos(0.0, 0.0, 0.0, 0.0), Key::pos(1.0, 0.0, 0.07, 0.0), Key::pos(2.0, 0.0, 0.0, 0.0)]),
                track("LeftArm", vec![Key::rot(0.0, 0.0, 0.0, 0.08), Key::rot(1.0, 0.0, 0.0, -0.08), Key::rot(2.0, 0.0, 0.0, 0.08)]),
                track("RightArm", vec![Key::rot(0.0, 0.0, 0.0, -0.08), Key::rot(1.0, 0.0, 0.0, 0.08), Key::rot(2.0, 0.0, 0.0, -0.08)]),
                track("Cape", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(1.0, 0.10, 0.0, 0.0), Key::rot(2.0, 0.0, 0.0, 0.0)]),
            ],
        },
        Clip {
            name: "jump".into(),
            duration: 1.0,
            tracks: vec![
                track("Body", vec![
                    Key::pos(0.0, 0.0, 0.0, 0.0),
                    Key::pos(0.18, 0.0, -0.22, 0.0),
                    Key::pos(0.55, 0.0, 1.55, 0.0),
                    Key::pos(0.85, 0.0, 0.0, 0.0),
                    Key::pos(1.0, 0.0, -0.10, 0.0),
                ]),
                track("LeftArm", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.55, 0.0, 0.0, 2.6), Key::rot(1.0, 0.0, 0.0, 0.0)]),
                track("RightArm", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.55, 0.0, 0.0, -2.6), Key::rot(1.0, 0.0, 0.0, 0.0)]),
                track("LeftLeg", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.55, 0.7, 0.0, 0.0), Key::rot(1.0, 0.0, 0.0, 0.0)]),
                track("RightLeg", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.55, -0.5, 0.0, 0.0), Key::rot(1.0, 0.0, 0.0, 0.0)]),
                track("Cape", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.55, 0.55, 0.0, 0.0), Key::rot(1.0, 0.0, 0.0, 0.0)]),
            ],
        },
        Clip {
            name: "flying_kick".into(),
            duration: 1.2,
            tracks: vec![
                track("Body", vec![
                    Key::new(0.0, Vec3::ZERO, Vec3::ZERO),
                    Key::new(0.25, Vec3::new(0.0, -0.18, 0.0), Vec3::new(0.0, 0.0, 0.0)),
                    Key::new(0.65, Vec3::new(0.0, 1.35, 0.9), Vec3::new(-0.5, 0.9, 0.0)),
                    Key::new(0.95, Vec3::new(0.0, 0.55, 1.5), Vec3::new(-0.2, 1.4, 0.0)),
                    Key::new(1.2, Vec3::new(0.0, 0.0, 1.7), Vec3::ZERO),
                ]),
                track("RightLeg", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.65, -1.85, 0.0, 0.0), Key::rot(1.2, 0.0, 0.0, 0.0)]),
                track("LeftLeg", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.65, 0.9, 0.0, 0.0), Key::rot(1.2, 0.0, 0.0, 0.0)]),
                track("LeftArm", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.65, 0.0, 0.0, 2.2), Key::rot(1.2, 0.0, 0.0, 0.0)]),
                track("RightArm", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.65, -1.4, 0.0, -0.6), Key::rot(1.2, 0.0, 0.0, 0.0)]),
                track("Cape", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.65, 0.9, 0.0, 0.0), Key::rot(1.2, 0.0, 0.0, 0.0)]),
            ],
        },
        Clip {
            name: "spin".into(),
            duration: 1.0,
            tracks: vec![
                track("Body", vec![
                    Key::new(0.0, Vec3::ZERO, Vec3::ZERO),
                    Key::new(0.5, Vec3::new(0.0, 0.85, 0.0), Vec3::new(0.0, std::f32::consts::PI, 0.0)),
                    Key::new(1.0, Vec3::ZERO, Vec3::new(0.0, std::f32::consts::TAU, 0.0)),
                ]),
                track("LeftArm", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.5, 0.0, 0.0, 1.5), Key::rot(1.0, 0.0, 0.0, 0.0)]),
                track("RightArm", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.5, 0.0, 0.0, -1.5), Key::rot(1.0, 0.0, 0.0, 0.0)]),
                track("Cape", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(0.5, 0.7, 0.0, 0.0), Key::rot(1.0, 0.0, 0.0, 0.0)]),
            ],
        },
        Clip {
            name: "superhero_landing".into(),
            duration: 1.4,
            tracks: vec![
                track("Body", vec![
                    Key::new(0.0, Vec3::new(0.0, 2.6, -0.6), Vec3::new(0.35, 0.0, 0.0)),
                    Key::new(0.45, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.30, 0.0, 0.0)),
                    Key::new(0.62, Vec3::new(0.0, -0.34, 0.0), Vec3::new(0.42, 0.0, 0.0)),
                    Key::new(1.0, Vec3::new(0.0, -0.05, 0.0), Vec3::new(0.08, 0.0, 0.0)),
                    Key::new(1.4, Vec3::ZERO, Vec3::ZERO),
                ]),
                track("RightArm", vec![Key::rot(0.0, -2.6, 0.0, 0.0), Key::rot(0.45, -0.4, 0.0, -0.9), Key::rot(0.62, 0.9, 0.0, -0.4), Key::rot(1.4, 0.0, 0.0, 0.0)]),
                track("LeftArm", vec![Key::rot(0.0, 0.6, 0.0, 0.8), Key::rot(0.62, 0.5, 0.0, 1.1), Key::rot(1.4, 0.0, 0.0, 0.0)]),
                track("LeftLeg", vec![Key::rot(0.0, 0.5, 0.0, 0.0), Key::rot(0.62, -1.15, 0.0, 0.25), Key::rot(1.4, 0.0, 0.0, 0.0)]),
                track("RightLeg", vec![Key::rot(0.0, -0.3, 0.0, 0.0), Key::rot(0.62, 0.75, 0.0, -0.25), Key::rot(1.4, 0.0, 0.0, 0.0)]),
                track("Cape", vec![Key::rot(0.0, 1.0, 0.0, 0.0), Key::rot(0.62, 0.45, 0.0, 0.0), Key::rot(1.4, 0.0, 0.0, 0.0)]),
            ],
        },
        Clip {
            name: "dance".into(),
            duration: 2.0,
            tracks: vec![
                track("Body", vec![
                    Key::new(0.0, Vec3::ZERO, Vec3::new(0.0, 0.0, -0.14)),
                    Key::new(0.5, Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.0, 0.0, 0.14)),
                    Key::new(1.0, Vec3::ZERO, Vec3::new(0.0, 0.0, -0.14)),
                    Key::new(1.5, Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.0, 0.0, 0.14)),
                    Key::new(2.0, Vec3::ZERO, Vec3::new(0.0, 0.0, -0.14)),
                ]),
                track("LeftArm", vec![Key::rot(0.0, 0.0, 0.0, 2.4), Key::rot(0.5, 0.0, 0.0, 0.4), Key::rot(1.0, 0.0, 0.0, 2.4), Key::rot(1.5, 0.0, 0.0, 0.4), Key::rot(2.0, 0.0, 0.0, 2.4)]),
                track("RightArm", vec![Key::rot(0.0, 0.0, 0.0, -0.4), Key::rot(0.5, 0.0, 0.0, -2.4), Key::rot(1.0, 0.0, 0.0, -0.4), Key::rot(1.5, 0.0, 0.0, -2.4), Key::rot(2.0, 0.0, 0.0, -0.4)]),
            ],
        },
        // --- State-machine clips (idle/walk/run/jump/fall/land/
        // attack/defend). Friendly action, nobody gets hit. ---
        Clip { name: "walk".into(), duration: 1.2, tracks: vec![
            track("Body", vec![Key::pos(0.0,0.0,0.0,0.0), Key::pos(0.3,0.0,0.07,0.25), Key::pos(0.6,0.0,0.0,0.5), Key::pos(0.9,0.0,0.07,0.75), Key::pos(1.2,0.0,0.0,1.0)]),
            track("LeftLeg", vec![Key::rot(0.0,0.65,0.0,0.0), Key::rot(0.6,-0.65,0.0,0.0), Key::rot(1.2,0.65,0.0,0.0)]),
            track("RightLeg", vec![Key::rot(0.0,-0.65,0.0,0.0), Key::rot(0.6,0.65,0.0,0.0), Key::rot(1.2,-0.65,0.0,0.0)]),
            track("LeftArm", vec![Key::rot(0.0,-0.55,0.0,0.12), Key::rot(0.6,0.55,0.0,0.12), Key::rot(1.2,-0.55,0.0,0.12)]),
            track("RightArm", vec![Key::rot(0.0,0.55,0.0,-0.12), Key::rot(0.6,-0.55,0.0,-0.12), Key::rot(1.2,0.55,0.0,-0.12)]),
        ]},
        Clip { name: "run".into(), duration: 0.8, tracks: vec![
            track("Body", vec![Key::new(0.0,Vec3::ZERO,Vec3::new(0.18,0.0,0.0)), Key::new(0.2,Vec3::new(0.0,0.14,0.45),Vec3::new(0.18,0.0,0.0)), Key::new(0.4,Vec3::new(0.0,0.0,0.9),Vec3::new(0.18,0.0,0.0)), Key::new(0.6,Vec3::new(0.0,0.14,1.35),Vec3::new(0.18,0.0,0.0)), Key::new(0.8,Vec3::new(0.0,0.0,1.8),Vec3::new(0.18,0.0,0.0))]),
            track("LeftLeg", vec![Key::rot(0.0,1.05,0.0,0.0), Key::rot(0.4,-1.05,0.0,0.0), Key::rot(0.8,1.05,0.0,0.0)]),
            track("RightLeg", vec![Key::rot(0.0,-1.05,0.0,0.0), Key::rot(0.4,1.05,0.0,0.0), Key::rot(0.8,-1.05,0.0,0.0)]),
            track("LeftArm", vec![Key::rot(0.0,-0.95,0.0,0.2), Key::rot(0.4,0.95,0.0,0.2), Key::rot(0.8,-0.95,0.0,0.2)]),
            track("RightArm", vec![Key::rot(0.0,0.95,0.0,-0.2), Key::rot(0.4,-0.95,0.0,-0.2), Key::rot(0.8,0.95,0.0,-0.2)]),
            track("Cape", vec![Key::rot(0.0,0.75,0.0,0.0), Key::rot(0.8,0.75,0.0,0.0)]),
        ]},
        Clip { name: "fall".into(), duration: 0.7, tracks: vec![
            track("Body", vec![Key::pos(0.0,0.0,1.55,0.0), Key::pos(0.7,0.0,0.12,0.0)]),
            track("LeftArm", vec![Key::rot(0.0,0.0,0.0,2.5), Key::rot(0.7,0.0,0.0,1.4)]),
            track("RightArm", vec![Key::rot(0.0,0.0,0.0,-2.5), Key::rot(0.7,0.0,0.0,-1.4)]),
            track("LeftLeg", vec![Key::rot(0.0,0.45,0.0,0.0), Key::rot(0.7,0.15,0.0,0.0)]),
            track("RightLeg", vec![Key::rot(0.0,-0.45,0.0,0.0), Key::rot(0.7,-0.15,0.0,0.0)]),
            track("Cape", vec![Key::rot(0.0,0.9,0.0,0.0), Key::rot(0.7,0.35,0.0,0.0)]),
        ]},
        Clip { name: "land".into(), duration: 0.55, tracks: vec![
            track("Body", vec![Key::pos(0.0,0.0,0.12,0.0), Key::pos(0.2,0.0,-0.30,0.0), Key::pos(0.55,0.0,0.0,0.0)]),
            track("LeftArm", vec![Key::rot(0.0,0.0,0.0,1.4), Key::rot(0.2,0.0,0.0,0.7), Key::rot(0.55,0.0,0.0,0.08)]),
            track("RightArm", vec![Key::rot(0.0,0.0,0.0,-1.4), Key::rot(0.2,0.0,0.0,-0.7), Key::rot(0.55,0.0,0.0,-0.08)]),
            track("LeftLeg", vec![Key::rot(0.0,0.15,0.0,0.1), Key::rot(0.2,-0.55,0.0,0.15), Key::rot(0.55,0.0,0.0,0.0)]),
            track("RightLeg", vec![Key::rot(0.0,-0.15,0.0,-0.1), Key::rot(0.2,0.55,0.0,-0.15), Key::rot(0.55,0.0,0.0,0.0)]),
        ]},
        Clip { name: "attack".into(), duration: 0.9, tracks: vec![
            track("Body", vec![Key::new(0.0,Vec3::ZERO,Vec3::ZERO), Key::new(0.3,Vec3::new(0.0,-0.12,-0.15),Vec3::new(0.0,-0.45,0.0)), Key::new(0.55,Vec3::new(0.0,0.05,0.55),Vec3::new(0.22,0.5,0.0)), Key::new(0.9,Vec3::ZERO,Vec3::ZERO)]),
            track("RightArm", vec![Key::rot(0.0,0.0,0.0,-0.1), Key::rot(0.3,1.5,0.0,-0.5), Key::rot(0.55,-1.9,0.0,-0.2), Key::rot(0.9,0.0,0.0,-0.1)]),
            track("LeftArm", vec![Key::rot(0.0,0.0,0.0,0.1), Key::rot(0.55,-0.7,0.0,0.7), Key::rot(0.9,0.0,0.0,0.1)]),
            track("Cape", vec![Key::rot(0.0,0.0,0.0,0.0), Key::rot(0.55,0.65,0.0,0.0), Key::rot(0.9,0.0,0.0,0.0)]),
        ]},
        Clip { name: "defend".into(), duration: 0.9, tracks: vec![
            track("Body", vec![Key::new(0.0,Vec3::ZERO,Vec3::ZERO), Key::new(0.25,Vec3::new(0.0,-0.16,-0.12),Vec3::new(0.14,0.0,0.0)), Key::new(0.65,Vec3::new(0.0,-0.16,-0.12),Vec3::new(0.14,0.0,0.0)), Key::new(0.9,Vec3::ZERO,Vec3::ZERO)]),
            track("LeftArm", vec![Key::rot(0.0,0.0,0.0,0.1), Key::rot(0.25,-1.25,0.0,0.55), Key::rot(0.65,-1.25,0.0,0.55), Key::rot(0.9,0.0,0.0,0.1)]),
            track("RightArm", vec![Key::rot(0.0,0.0,0.0,-0.1), Key::rot(0.25,-1.25,0.0,-0.55), Key::rot(0.65,-1.25,0.0,-0.55), Key::rot(0.9,0.0,0.0,-0.1)]),
            track("LeftLeg", vec![Key::rot(0.0,0.0,0.0,0.0), Key::rot(0.25,-0.4,0.0,0.12), Key::rot(0.9,0.0,0.0,0.0)]),
            track("RightLeg", vec![Key::rot(0.0,0.0,0.0,0.0), Key::rot(0.25,0.4,0.0,-0.12), Key::rot(0.9,0.0,0.0,0.0)]),
        ]},
    ]
}

/// Blend two clips' poses (animation blending foundation):
/// applies A then B weighted by `w` (0=A, 1=B) on shared nodes.
pub fn blend_apply(a: &Clip, b: &Clip, root: &mut Node,
                   rest: &[(String, Vec3, Quat, Vec3)], ta: f32, tb: f32, w: f32) {
    a.apply(root, rest, ta);
    let w = w.clamp(0.0, 1.0);
    // Nodes posed by A but not by B blend back to rest pose, so a
    // crossfade never pops when it ends (A1 segment blend).
    for (name, rest_pos, rest_rot, rest_scale) in rest {
        if b.tracks.iter().any(|t| &t.node == name) {
            continue;
        }
        if let Some(node) = root.find_mut(name) {
            node.transform.position = node.transform.position.lerp(*rest_pos, w);
            node.transform.rotation = node.transform.rotation.slerp(*rest_rot, w);
            node.transform.scale = node.transform.scale.lerp(*rest_scale, w);
        }
    }
    for track in &b.tracks {
        let (offset, rot, scale) = track.sample(tb);
        if let Some(node) = find_track_node(root, &track.node) {
            let (rest_pos, rest_rot, rest_scale) = rest_of(rest, &track.node);
            let target_pos = rest_pos + offset;
            node.transform.position = node.transform.position.lerp(target_pos, w);
            node.transform.rotation = node.transform.rotation.slerp(rot * rest_rot, w);
            let target_scale = Vec3::new(rest_scale.x*scale.x, rest_scale.y*scale.y, rest_scale.z*scale.z);
            node.transform.scale = node.transform.scale.lerp(target_scale, w);
        }
    }
}

pub fn find_clip(name: &str) -> Option<Clip> {
    let normalized = name.to_lowercase().replace([' ', '-'], "_");
    clip_library().into_iter().find(|c| c.name == normalized)
}

// ------------------------------------------------- additive layers (A2)

/// Names in the subtree rooted at `mask` (mask node included), for
/// additive-layer masking. Empty when the mask node does not exist.
fn subtree_names(root: &Node, mask: &str) -> Vec<String> {
    fn collect(node: &Node, out: &mut Vec<String>) {
        out.push(node.name.clone());
        for child in &node.children {
            collect(child, out);
        }
    }
    let mut out = Vec::new();
    if let Some(node) = root.find(mask) {
        collect(node, &mut out);
    }
    out
}

/// Add one node's weighted delta onto its current (base-posed)
/// transform: position offset added, rotation delta premultiplied,
/// scale multiplier blended toward 1 by weight. Weight 0 is a no-op,
/// so unused layers keep existing movies byte-identical.
fn add_delta(root: &mut Node, node_name: &str, offset: Vec3, rot: Quat,
             scale: Vec3, weight: f32) {
    if weight == 0.0 {
        return;
    }
    if let Some(node) = find_track_node(root, node_name) {
        node.transform.position = node.transform.position + offset * weight;
        let delta = Quat::IDENTITY.slerp(rot, weight);
        node.transform.rotation = delta * node.transform.rotation;
        let m = Vec3::ONE.lerp(scale, weight);
        node.transform.scale = Vec3::new(
            node.transform.scale.x * m.x,
            node.transform.scale.y * m.y,
            node.transform.scale.z * m.z,
        );
    }
}

/// Additive clip layer (roadmap A2): the layer clip's pose delta
/// from rest (its sampled offset/rotation/scale, exactly as
/// `Clip::apply` interprets them) added onto the current base pose
/// with `weight`. `mask` restricts the layer to one node's subtree
/// (e.g. "Chest" for upper-body-only life). Layer time loops over
/// the clip duration, so a layer authored once runs under every
/// segment; sample it with global movie time for phase continuity
/// across segment crossfades.
pub fn additive_apply(clip: &Clip, root: &mut Node, t: f32, weight: f32,
                      mask: Option<&str>) {
    if weight == 0.0 {
        return;
    }
    let allowed = mask.map(|m| subtree_names(root, m));
    let local = if clip.duration > 0.01 { t % clip.duration } else { 0.0 };
    for track in &clip.tracks {
        if let Some(names) = &allowed {
            if !names.iter().any(|n| n == &track.node) {
                continue;
            }
        }
        let (offset, rot, scale) = track.sample(local);
        add_delta(root, &track.node, offset, rot, scale, weight);
    }
}

/// Procedural breathing/idle layer (roadmap A2): chest expansion,
/// shoulder/body rise, head bob, arm sway and cape/aura swell as a
/// deterministic sine of global movie time. `period` is seconds per
/// breath, `depth` scales every amplitude (1 = authored life,
/// 0 = off). Conventional node names are posed when present
/// (Chest/Hips/Body/Head/LeftArm/RightArm/Cape/Aura), missing
/// nodes are skipped, so any cast member can breathe. Sampling
/// with global time keeps the phase continuous across segment
/// boundaries and crossfades — no reset pop.
pub fn breathing_apply(root: &mut Node, t: f32, period: f32, depth: f32) {
    if depth == 0.0 || period <= 0.01 {
        return;
    }
    // Inhale amount 0..1: 0 at t=0, full at half period, periodic.
    let inhale = 0.5 - 0.5 * (std::f32::consts::TAU * t / period).cos();
    let sway = (std::f32::consts::TAU * t / period).sin();
    let d = depth;
    // Chest expands on the inhale.
    add_delta(root, "Chest", Vec3::new(0.0, 0.012 * d * inhale, 0.0),
              Quat::IDENTITY,
              Vec3::new(1.0 + 0.045 * d * inhale, 1.0 + 0.02 * d * inhale,
                        1.0 + 0.03 * d * inhale), 1.0);
    // Body rise: Hips on humanoids, Body on the fruit heroes.
    for name in ["Hips", "Body"] {
        add_delta(root, name, Vec3::new(0.0, 0.035 * d * inhale, 0.0),
                  Quat::IDENTITY, Vec3::ONE, 1.0);
    }
    // Head bob + slight counter-tilt, arms sway with the breath.
    add_delta(root, "Head", Vec3::new(0.0, 0.015 * d * inhale, 0.0),
              Quat::from_euler(0.02 * d * sway, 0.0, 0.03 * d * sway),
              Vec3::ONE, 1.0);
    add_delta(root, "LeftArm", Vec3::ZERO,
              Quat::from_euler(0.0, 0.0, 0.04 * d * inhale), Vec3::ONE, 1.0);
    add_delta(root, "RightArm", Vec3::ZERO,
              Quat::from_euler(0.0, 0.0, -0.04 * d * inhale), Vec3::ONE, 1.0);
    // Cape lift and aura swell follow the same breath.
    add_delta(root, "Cape", Vec3::ZERO,
              Quat::from_euler(0.05 * d * inhale, 0.0, 0.0), Vec3::ONE, 1.0);
    let aura = 1.0 + 0.04 * d * inhale;
    add_delta(root, "Aura", Vec3::ZERO, Quat::IDENTITY,
              Vec3::new(aura, aura, aura), 1.0);
}


// ------------------------------------------------- state machine
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimState { Idle, Walk, Run, Jump, Fall, Land, Attack, Defend }
impl AnimState {
    pub fn name(&self) -> &'static str {
        match self { Self::Idle=>"idle", Self::Walk=>"walk", Self::Run=>"run",
            Self::Jump=>"jump", Self::Fall=>"fall", Self::Land=>"land",
            Self::Attack=>"attack", Self::Defend=>"defend" }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Idle, Self::Walk, Self::Run, Self::Jump, Self::Fall, Self::Land, Self::Attack, Self::Defend]
            .into_iter().find(|s| s.name() == name.to_lowercase().replace([' ','-'], "_"))
    }
    pub fn can_transition(&self, to: AnimState) -> bool {
        use AnimState::*;
        if *self == to { return true; }
        matches!((self, to),
            (Idle, Walk|Run|Jump|Attack|Defend)
            | (Walk, Idle|Run|Jump|Attack|Defend)
            | (Run, Idle|Walk|Jump|Attack)
            | (Jump, Fall)
            | (Fall, Land)
            | (Land, Idle|Walk|Run|Attack|Defend)
            | (Attack, Idle|Defend|Walk)
            | (Defend, Idle|Attack|Walk))
    }
}

/// Animation state machine with crossfade blending: transitions
/// blend clip poses over `blend_duration`, so poses never pop.
#[derive(Clone, Debug)]
pub struct StateMachine {
    pub current: AnimState,
    pub previous: Option<AnimState>,
    pub time: f32,
    pub prev_time: f32,
    pub blend: f32, // 0..1 progress of current crossfade
    pub blend_duration: f32,
}
impl Default for StateMachine {
    fn default() -> Self {
        Self { current: AnimState::Idle, previous: None, time: 0.0,
               prev_time: 0.0, blend: 1.0, blend_duration: 0.25 }
    }
}
impl StateMachine {
    pub fn transition(&mut self, to: AnimState) -> bool {
        if to == self.current { return true; }
        if !self.current.can_transition(to) { return false; }
        self.previous = Some(self.current);
        self.prev_time = self.time;
        self.current = to;
        self.time = 0.0;
        self.blend = 0.0;
        true
    }
    pub fn update(&mut self, dt: f32) {
        self.time += dt.max(0.0);
        self.prev_time += dt.max(0.0);
        if self.blend < 1.0 {
            self.blend = (self.blend + dt.max(0.0) / self.blend_duration.max(0.01)).min(1.0);
            if self.blend >= 1.0 { self.previous = None; }
        }
    }
    /// Pose `root` for the current state, crossfading from previous.
    /// `lookup` resolves a state name to a clip (character clips first).
    pub fn apply(&self, root: &mut Node, rest: &[(String, Vec3, Quat, Vec3)],
                 lookup: &dyn Fn(&str) -> Option<Clip>) {
        let Some(cur) = lookup(self.current.name()) else { return };
        let t = if matches!(self.current, AnimState::Idle|AnimState::Walk|AnimState::Run|AnimState::Defend) {
            self.time % cur.duration.max(0.01)
        } else { self.time.min(cur.duration) };
        match (self.previous, self.blend < 1.0) {
            (Some(prev), true) => {
                if let Some(prev_clip) = lookup(prev.name()) {
                    let pt = self.prev_time % prev_clip.duration.max(0.01);
                    // Smoothstep crossfade weight.
                    let w = self.blend * self.blend * (3.0 - 2.0 * self.blend);
                    blend_apply(&prev_clip, &cur, root, rest, pt, t, w);
                    return;
                }
                cur.apply(root, rest, t);
            }
            _ => cur.apply(root, rest, t),
        }
    }
}

/// World position of a named node (accumulated parent transforms).
pub fn world_position(root: &Node, name: &str) -> Option<Vec3> {
    fn walk(node: &Node, parent: crate::math::Mat4, name: &str) -> Option<Vec3> {
        let world = parent * node.transform.matrix();
        if node.name == name {
            return Some(world.transform_point(Vec3::ZERO));
        }
        node.children.iter().find_map(|c| walk(c, world, name))
    }
    walk(root, crate::math::Mat4::IDENTITY, name)
}

/// Foot-locking metric: mean horizontal speed (units/s) of a foot
/// while it is in ground contact (lowest 25% of its height range).
/// A perfectly planted foot scores ~0; skating feet score high.
pub fn foot_slide_metric(clip: &Clip, root: &Node, rest: &[(String, Vec3, Quat, Vec3)],
                         foot: &str) -> f32 {
    let steps = 48;
    let mut positions = Vec::new();
    for i in 0..=steps {
        let mut posed = root.clone();
        clip.apply(&mut posed, rest, clip.duration * i as f32 / steps as f32);
        match world_position(&posed, foot) {
            Some(p) => positions.push(p),
            None => return f32::NAN,
        }
    }
    let (min_y, max_y) = positions.iter().fold((f32::INFINITY, f32::NEG_INFINITY),
        |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    let contact_y = min_y + (max_y - min_y) * 0.25;
    let dt = clip.duration / steps as f32;
    let (mut total, mut count) = (0.0f32, 0usize);
    for pair in positions.windows(2) {
        if pair[0].y <= contact_y && pair[1].y <= contact_y {
            let dx = pair[1].x - pair[0].x;
            let dz = pair[1].z - pair[0].z;
            total += (dx * dx + dz * dz).sqrt() / dt;
            count += 1;
        }
    }
    if count == 0 { 0.0 } else { total / count as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::watermelon_superhero;

    #[test]
    fn library_has_hero_clips() {
        for name in ["idle", "jump", "flying_kick", "spin", "superhero_landing", "dance"] {
            assert!(find_clip(name).is_some(), "{name}");
        }
        assert!(find_clip("flying kick").is_some());
        assert!(find_clip("nope").is_none());
    }

    #[test]
    fn jump_peaks_in_middle() {
        let clip = find_clip("jump").unwrap();
        let body = clip.tracks.iter().find(|t| t.node == "Body").unwrap();
        let (start, _, _) = body.sample(0.0);
        let (mid, _, _) = body.sample(0.55);
        assert!(mid.y > start.y + 1.0);
    }

    #[test]
    fn scale_keys_grow_energy_effects() {
        let clip = Clip {
            name: "burst".into(),
            duration: 1.0,
            tracks: vec![track("Body", vec![
                Key::scale_key(0.0, 0.01, 0.01, 0.01),
                Key::scale_key(1.0, 3.0, 3.0, 3.0),
            ])],
        };
        let mut hero = watermelon_superhero();
        let rest = capture_rest(&hero);
        let rest_scale = hero.find("Body").unwrap().transform.scale;
        clip.apply(&mut hero, &rest, 1.0);
        let grown = hero.find("Body").unwrap().transform.scale;
        assert!(grown.x > rest_scale.x * 2.9);
    }

    #[test]
    fn state_machine_transitions_and_no_pops() {
        let mut sm = StateMachine::default();
        assert!(!sm.transition(AnimState::Fall), "idle->fall must be rejected");
        assert!(sm.transition(AnimState::Walk));
        assert!(sm.transition(AnimState::Jump));
        assert!(!sm.transition(AnimState::Walk), "jump->walk must be rejected");
        assert!(sm.transition(AnimState::Fall));
        assert!(sm.transition(AnimState::Land));
        assert!(sm.transition(AnimState::Idle));
        for name in ["idle","walk","run","jump","fall","land","attack","defend"] {
            assert!(find_clip(name).is_some(), "{name} clip");
            assert!(AnimState::from_name(name).is_some());
        }
        // Crossfade: Body position moves smoothly, no pop steps.
        let mut hero = watermelon_superhero();
        let rest = capture_rest(&hero);
        let mut sm = StateMachine::default();
        sm.update(0.9);
        assert!(sm.transition(AnimState::Attack));
        let mut prev: Option<Vec3> = None;
        for _ in 0..30 {
            sm.update(1.0 / 60.0);
            sm.apply(&mut hero, &rest, &|n| find_clip(n));
            let pos = hero.find("Body").unwrap().transform.position;
            if let Some(p) = prev {
                assert!((pos - p).length() < 0.12, "pop: {p:?} -> {pos:?}");
            }
            prev = Some(pos);
        }
    }

    #[test]
    fn foot_slide_metric_distinguishes_planted_from_skating() {
        let hero = watermelon_superhero();
        let rest = capture_rest(&hero);
        // Planted: foot node held still while body idles.
        let planted = Clip { name: "planted".into(), duration: 1.0, tracks: vec![
            track("LeftLeg", vec![Key::rot(0.0,0.0,0.0,0.0), Key::rot(1.0,0.0,0.0,0.0)])] };
        // Skating: leg swings fast at ground level.
        let skating = Clip { name: "skating".into(), duration: 1.0, tracks: vec![
            track("LeftLeg", vec![Key::rot(0.0,-0.8,0.0,0.0), Key::rot(0.5,0.8,0.0,0.0), Key::rot(1.0,-0.8,0.0,0.0)])] };
        let a = foot_slide_metric(&planted, &hero, &rest, "Shoe");
        let b = foot_slide_metric(&skating, &hero, &rest, "Shoe");
        assert!(a < 0.01, "planted slide {a}");
        assert!(b > 0.5, "skating slide {b}");
        assert!(foot_slide_metric(&planted, &hero, &rest, "Nope").is_nan());
    }

    #[test]
    fn apply_poses_hero() {
        let mut hero = watermelon_superhero();
        let rest = capture_rest(&hero);
        let rest_y = hero.find("Body").unwrap().transform.position.y;
        find_clip("jump").unwrap().apply(&mut hero, &rest, 0.55);
        assert!(hero.find("Body").unwrap().transform.position.y > rest_y + 1.0);
    }

    #[test]
    fn easing_curves_endpoints_and_character() {
        for ease in [Ease::Smooth, Ease::Linear, Ease::EaseIn, Ease::EaseOut,
                     Ease::EaseInOut, Ease::BackIn, Ease::BackOut, Ease::Bounce] {
            assert!(ease.apply(0.0).abs() < 1e-6, "{} start", ease.name());
            assert!((ease.apply(1.0) - 1.0).abs() < 1e-6, "{} end", ease.name());
            assert_eq!(Ease::from_name(ease.name()), Some(ease));
        }
        assert_eq!(Ease::from_name("anticipation"), Some(Ease::BackIn));
        assert_eq!(Ease::from_name("overshoot"), Some(Ease::BackOut));
        assert_eq!(Ease::from_name("wobbly"), None);
        // Default Smooth is exactly the original smoothstep.
        for u in [0.1f32, 0.25, 0.5, 0.9] {
            assert_eq!(Ease::Smooth.apply(u), u * u * (3.0 - 2.0 * u));
        }
        // Character: ease_out runs ahead, ease_in lags, back curves
        // leave [0,1] mid-segment, bounce touches down then rises.
        assert!(Ease::EaseOut.apply(0.25) > 0.5);
        assert!(Ease::EaseIn.apply(0.75) < 0.5);
        assert!(Ease::BackIn.apply(0.4) < 0.0, "anticipation dips back");
        assert!(Ease::BackOut.apply(0.7) > 1.0, "overshoot passes target");
        assert!(Ease::Bounce.apply(0.364) > 0.99 && Ease::Bounce.apply(0.545) < 0.8,
            "bounce touches down then rebounds");
        // Monotonic where the curve promises it.
        for ease in [Ease::Linear, Ease::EaseIn, Ease::EaseOut, Ease::EaseInOut, Ease::Smooth] {
            let mut prev = 0.0;
            for i in 1..=20 {
                let v = ease.apply(i as f32 / 20.0);
                assert!(v >= prev, "{} not monotonic", ease.name());
                prev = v;
            }
        }
        // Destination-key easing drives track sampling.
        let track = track("Body", vec![
            Key::pos(0.0, 0.0, 0.0, 0.0),
            Key::pos(1.0, 0.0, 1.0, 0.0).with_ease(Ease::EaseIn),
        ]);
        let (early, _, _) = track.sample(0.5);
        assert!(early.y < 0.2, "ease_in lags: {}", early.y);
        assert_eq!(crossfade_weight(0.0, 0.4), 0.0);
        assert_eq!(crossfade_weight(0.4, 0.4), 1.0);
        assert_eq!(crossfade_weight(0.0, 0.0), 1.0);
    }

    #[test]
    fn crossfade_blend_is_continuous_across_boundary() {
        // A poses Body+RightArm, B poses only RightArm: Body must
        // blend back to rest instead of popping at fade end.
        let a = Clip { name: "a".into(), duration: 1.0, tracks: vec![
            track("Body", vec![Key::pos(0.0, 0.0, 0.8, 0.0), Key::pos(1.0, 0.0, 0.8, 0.0)]),
            track("RightArm", vec![Key::rot(0.0, 0.0, 0.0, -2.0), Key::rot(1.0, 0.0, 0.0, -2.0)]),
        ]};
        let b = Clip { name: "b".into(), duration: 1.0, tracks: vec![
            track("RightArm", vec![Key::rot(0.0, 0.0, 0.0, 0.0), Key::rot(1.0, 0.0, 0.0, 0.0)]),
        ]};
        let mut hero = watermelon_superhero();
        let rest = capture_rest(&hero);
        let rest_y = hero.find("Body").unwrap().transform.position.y;
        let fade = 0.4f32;
        let mut prev: Option<Vec3> = None;
        let mut max_step = 0.0f32;
        for i in 0..=40 {
            let elapsed = fade * i as f32 / 40.0;
            let w = crossfade_weight(elapsed, fade);
            blend_apply(&a, &b, &mut hero, &rest, 1.0, elapsed, w);
            let pos = hero.find("Body").unwrap().transform.position;
            if let Some(p) = prev {
                max_step = max_step.max((pos - p).length());
            }
            prev = Some(pos);
        }
        assert!(max_step < 0.05, "crossfade pop step {max_step}");
        let end_y = hero.find("Body").unwrap().transform.position.y;
        assert!((end_y - rest_y).abs() < 1e-4, "Body back at rest: {end_y} vs {rest_y}");
        // Hard cut comparison: same boundary without fade jumps 0.8.
        let mut hero2 = watermelon_superhero();
        a.apply(&mut hero2, &rest, 1.0);
        let before = hero2.find("Body").unwrap().transform.position;
        b.apply(&mut hero2, &rest, 0.0);
        // b has no Body track, so a hard segment cut in the CLI
        // (fresh scene clone) drops Body straight to rest:
        let jump = (before.y - rest_y).abs();
        assert!(jump > 0.7, "hard-cut jump {jump}");
    }

    fn layered_hero() -> Node {
        let mut root = Node::new("Hero");
        let mut hips = Node::new("Hips");
        hips.transform.position = Vec3::new(0.0, 1.6, 0.0);
        let mut chest = Node::new("Chest");
        chest.transform.position = Vec3::new(0.0, 1.0, 0.0);
        chest.transform.scale = Vec3::new(1.16, 0.92, 0.74);
        let mut head = Node::new("Head");
        head.transform.position = Vec3::new(0.0, 0.8, 0.0);
        chest.children.push(head);
        hips.children.push(chest);
        let mut arm = Node::new("LeftArm");
        arm.transform.position = Vec3::new(-0.7, 1.3, 0.0);
        hips.children.push(arm);
        root.children.push(hips);
        root
    }

    #[test]
    fn additive_layer_adds_weighted_delta_and_mask() {
        // Layer clip: Chest rises + scales, LeftArm rotates.
        let layer = Clip { name: "life".into(), duration: 2.0, tracks: vec![
            track("Chest", vec![
                Key::new(0.0, Vec3::ZERO, Vec3::ZERO),
                Key::new(1.0, Vec3::new(0.0, 0.2, 0.0), Vec3::ZERO),
                Key::new(2.0, Vec3::ZERO, Vec3::ZERO)]),
            track("LeftArm", vec![
                Key::rot(0.0, 0.0, 0.0, 0.0),
                Key::rot(1.0, 0.0, 0.0, 0.4),
                Key::rot(2.0, 0.0, 0.0, 0.0)]),
        ]};
        // Weight 0 = exact no-op (byte-identical when unused).
        let mut hero = layered_hero();
        additive_apply(&layer, &mut hero, 1.0, 0.0, None);
        assert_eq!(hero.find("Chest").unwrap().transform.position.y, 1.0);
        // Full weight at peak adds the whole delta onto the base pose.
        let mut hero = layered_hero();
        hero.find_mut("Chest").unwrap().transform.position.y = 1.5; // base clip pose
        additive_apply(&layer, &mut hero, 1.0, 1.0, None);
        assert!((hero.find("Chest").unwrap().transform.position.y - 1.7).abs() < 1e-5);
        let arm_rot = hero.find("LeftArm").unwrap().transform.rotation;
        assert!(arm_rot.rotate(Vec3::new(1.0, 0.0, 0.0)).y > 0.3, "arm delta rotated");
        // Half weight = half delta; layer time loops (t=3 == t=1).
        let mut hero = layered_hero();
        additive_apply(&layer, &mut hero, 3.0, 0.5, None);
        assert!((hero.find("Chest").unwrap().transform.position.y - 1.1).abs() < 1e-5);
        // Mask to Chest subtree: arm untouched, chest still posed.
        let mut hero = layered_hero();
        additive_apply(&layer, &mut hero, 1.0, 1.0, Some("Chest"));
        assert!((hero.find("Chest").unwrap().transform.position.y - 1.2).abs() < 1e-5);
        assert_eq!(hero.find("LeftArm").unwrap().transform.rotation, Quat::IDENTITY);
    }

    #[test]
    fn breathing_is_periodic_continuous_and_expands_chest() {
        let period = 3.0f32;
        let chest_at = |t: f32| {
            let mut hero = layered_hero();
            breathing_apply(&mut hero, t, period, 1.0);
            let chest = hero.find("Chest").unwrap();
            (chest.transform.scale.x, chest.transform.position.y,
             hero.find("Hips").unwrap().transform.position.y)
        };
        // Exhaled at t=0, full inhale at half period.
        let (sx0, _, hips0) = chest_at(0.0);
        let (sx1, cy1, hips1) = chest_at(period / 2.0);
        assert!((sx0 - 1.16).abs() < 1e-5, "exhale rest scale {sx0}");
        assert!(sx1 > sx0 * 1.04, "chest expands {sx0} -> {sx1}");
        assert!(cy1 > 1.0 && hips1 > hips0, "body rises on inhale");
        // Periodic: same phase one period later, any global offset.
        let a = chest_at(1.1);
        let b = chest_at(1.1 + period);
        let c = chest_at(1.1 + 7.0 * period);
        assert!((a.0 - b.0).abs() < 1e-5 && (a.0 - c.0).abs() < 1e-4);
        // Continuous across a segment boundary: tiny time steps
        // never pop, including across the period wrap.
        let mut prev = chest_at(2.9);
        for i in 1..=40 {
            let cur = chest_at(2.9 + i as f32 * 0.01);
            assert!((cur.0 - prev.0).abs() < 0.01, "breath pop at step {i}");
            assert!((cur.2 - prev.2).abs() < 0.01, "hips pop at step {i}");
            prev = cur;
        }
        // Depth 0 = exact no-op.
        let mut hero = layered_hero();
        breathing_apply(&mut hero, 1.5, period, 0.0);
        assert_eq!(hero.find("Chest").unwrap().transform.scale.x, 1.16);
    }
}

pub fn dance_sample(t: f32, phase: f32) -> (f32, f32) { let s = ((t * 2.2 + phase * std::f32::consts::TAU).sin()).abs(); (s * 0.35, 1.0 - s * 0.12) }
pub fn blob_shadow_scale(bounce: f32) -> f32 { (1.0 - bounce * 0.8).clamp(0.45, 1.0) }
