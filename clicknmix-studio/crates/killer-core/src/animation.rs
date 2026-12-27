//! Animation clips: keyframed node poses sampled over time.
//! A clip poses named nodes (Body, LeftArm, ...) relative to rest pose.
//! v0.3 grows this into a full timeline/motion system with blending.

use crate::math::{Quat, Vec3};
use crate::scene::Node;

#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub time: f32,
    pub position: Vec3,
    /// Euler radians (x, y, z).
    pub rotation: Vec3,
    /// Scale multiplier relative to rest scale (energy effects grow /
    /// shrink: auras, portals, shockwaves, explosions). ONE = rest.
    pub scale: Vec3,
}

impl Key {
    pub fn new(time: f32, position: Vec3, rotation: Vec3) -> Self {
        Self { time, position, rotation, scale: Vec3::ONE }
    }
    pub fn scale_key(time: f32, sx: f32, sy: f32, sz: f32) -> Self {
        Self { time, position: Vec3::ZERO, rotation: Vec3::ZERO, scale: Vec3::new(sx, sy, sz) }
    }
    pub fn pos(time: f32, x: f32, y: f32, z: f32) -> Self {
        Self { time, position: Vec3::new(x, y, z), rotation: Vec3::ZERO, scale: Vec3::ONE }
    }
    pub fn rot(time: f32, x: f32, y: f32, z: f32) -> Self {
        Self { time, position: Vec3::ZERO, rotation: Vec3::new(x, y, z), scale: Vec3::ONE }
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
                // Smoothstep easing for cinematic motion.
                let u = (t - a.time) / span;
                let e = u * u * (3.0 - 2.0 * u);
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

impl Clip {
    /// Applies the pose at time `t` (seconds, clamped) onto a character
    /// whose rest transforms were captured in `rest` (name -> (pos, rot)).
    pub fn apply(&self, root: &mut Node, rest: &[(String, Vec3, Quat, Vec3)], t: f32) {
        let t = t.clamp(0.0, self.duration);
        for track in &self.tracks {
            let (offset, rot, scale) = track.sample(t);
            if let Some(node) = root.find_mut(&track.node) {
                let (rest_pos, rest_rot, rest_scale) = rest
                    .iter()
                    .find(|(n, _, _, _)| n == &track.node)
                    .map(|(_, p, r, s)| (*p, *r, *s))
                    .unwrap_or((Vec3::ZERO, Quat::IDENTITY, Vec3::ONE));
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
    for track in &b.tracks {
        let (offset, rot, scale) = track.sample(tb);
        if let Some(node) = root.find_mut(&track.node) {
            let (rest_pos, rest_rot, rest_scale) = rest.iter()
                .find(|(n, _, _, _)| n == &track.node)
                .map(|(_, p, r, s)| (*p, *r, *s))
                .unwrap_or((Vec3::ZERO, Quat::IDENTITY, Vec3::ONE));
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
}
