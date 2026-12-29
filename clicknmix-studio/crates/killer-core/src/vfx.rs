//! Particle VFX engine v1 (Killer 3.0): deterministic seeded
//! simulation — emitter, lifecycle (spawn/update/collide/expire),
//! velocity, gravity, turbulence, floor collision. Same seed +
//! preset + time always yields identical particles (visual
//! regression safe). Presets are reusable, configurable, and
//! timeline-driven from Killer: hero.vfx("solar_sword", seed, t)
//! and studio.vfx("void_portal", x, y, z, seed, t).

use crate::math::{Quat, Vec3};
use crate::scene::{Color, Material, Mesh, Node};

pub const PRESETS: [&str; 7] = ["solar_sword", "void_portal", "lightning",
    "energy_shield", "shockwave", "energy_beam", "burst"];

#[derive(Clone, Debug, PartialEq)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub size: f32,
    pub life: f32,      // remaining 0..1 fraction
    pub color: Color,
}

#[derive(Clone, Debug)]
pub struct Emitter {
    pub preset: String,
    pub count: usize,
    pub speed: f32,
    pub spread: f32,
    pub gravity: f32,
    /// Velocity damping per second (A8: authored drag).
    pub drag: f32,
    pub turbulence: f32,
    pub lifetime: f32,
    pub size: f32,
    pub color: Color,
    pub core_color: Color,
    pub direction: Vec3,
}

impl Emitter {
    pub fn preset(name: &str) -> Result<Emitter, String> {
        let base = Emitter { preset: name.into(), count: 90, speed: 2.2, spread: 0.55,
            gravity: -1.6, drag: 0.55, turbulence: 0.7, lifetime: 1.4, size: 0.055,
            color: Color::rgb(1.0,0.82,0.25), core_color: Color::rgb(1.0,0.96,0.72),
            direction: Vec3::new(0.0, 1.0, 0.25) };
        Ok(match name {
            "solar_sword" => Emitter { count: 110, speed: 2.8, spread: 0.4,
                gravity: -0.9, turbulence: 0.9, ..base },
            "void_portal" => Emitter { count: 140, speed: 1.1, spread: 1.0,
                gravity: 0.35, turbulence: 1.6, lifetime: 2.2, size: 0.065,
                color: Color::rgb(0.62,0.22,1.0), core_color: Color::rgb(0.88,0.62,1.0),
                direction: Vec3::new(0.0, 0.25, 1.0), ..base },
            "lightning" => Emitter { count: 70, speed: 4.2, spread: 0.3,
                gravity: -0.4, turbulence: 2.4, lifetime: 0.7, size: 0.045,
                color: Color::rgb(0.65,0.85,1.0), core_color: Color::rgb(1.0,1.0,1.0),
                direction: Vec3::new(0.35, -1.0, 0.2), ..base },
            "energy_shield" => Emitter { count: 100, speed: 0.8, spread: 1.0,
                gravity: 0.15, turbulence: 0.5, lifetime: 1.8, size: 0.05,
                color: Color::rgb(0.30,0.85,1.0), core_color: Color::rgb(0.85,0.98,1.0),
                direction: Vec3::new(0.0, 0.4, 1.0), ..base },
            "shockwave" => Emitter { count: 130, speed: 3.6, spread: 1.0,
                gravity: -2.6, turbulence: 0.8, lifetime: 1.1, size: 0.07,
                color: Color::rgb(1.0,0.62,0.25), core_color: Color::rgb(1.0,0.90,0.60),
                direction: Vec3::new(0.0, 0.55, 0.0), ..base },
            // A8 event burst: radial energy sparks, strong drag so
            // they flare out then hang and fall (transformation).
            "burst" => Emitter { count: 130, speed: 3.4, spread: 1.0,
                gravity: -1.9, drag: 1.15, turbulence: 0.9, lifetime: 1.2,
                size: 0.055, color: Color::rgb(0.10,0.55,1.0),
                core_color: Color::rgb(0.85,0.95,1.0), ..base },
            "energy_beam" => Emitter { count: 120, speed: 5.0, spread: 0.12,
                gravity: 0.0, turbulence: 0.35, lifetime: 0.9, size: 0.05,
                color: Color::rgb(0.62,0.22,1.0), core_color: Color::rgb(0.95,0.85,1.0),
                direction: Vec3::new(1.0, 0.12, 0.0), ..base },
            other => return Err(format!(
                "unknown VFX preset '{other}' (solar_sword|void_portal|lightning|energy_shield|shockwave|energy_beam|burst)")),
        })
    }
}

/// Deterministic xorshift64* RNG (seeded; no system randomness).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        let mut x = self.0.max(1);
        x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
        self.0 = x;
        ((x.wrapping_mul(0x2545F4914F6CDD1D) >> 40) as f32) / (1u64 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 { lo + self.next() * (hi - lo) }
}

/// Simulate the emitter at time `t` (seconds since effect start).
/// Fixed-step integration (1/120s) so results are frame-rate
/// independent and reproducible. Particles bounce on y=0 floor.
pub fn simulate(emitter: &Emitter, seed: u64, t: f32, origin: Vec3) -> Vec<Particle> {
    let mut rng = Rng(seed ^ 0x9E3779B97F4A7C15);
    let dir = emitter.direction.normalize();
    // Orthonormal basis around direction for spread cone.
    let helper = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::new(1.0, 0.0, 0.0) };
    let u = dir.cross(helper).normalize();
    let v = dir.cross(u).normalize();
    struct P { pos: Vec3, vel: Vec3, age: f32, life: f32, size: f32, phase: f32, core: bool }
    let mut parts: Vec<P> = (0..emitter.count).map(|i| {
        let birth = (i as f32 / emitter.count as f32) * emitter.lifetime * 0.55;
        let life = emitter.lifetime * rng.range(0.55, 1.15);
        let spread = emitter.spread;
        let vel_dir = (dir + u * rng.range(-spread, spread) + v * rng.range(-spread, spread)).normalize();
        // Radial presets start on a ring/disc around the origin.
        let start = match emitter.preset.as_str() {
            "void_portal" => {
                let a = rng.range(0.0, std::f32::consts::TAU);
                let r = rng.range(0.75, 1.25);
                origin + Vec3::new(a.cos() * r, a.sin() * r, rng.range(-0.08, 0.08))
            }
            "energy_shield" => {
                let a = rng.range(0.0, std::f32::consts::TAU);
                let b = rng.range(-0.9, 0.9);
                origin + Vec3::new(a.cos() * b.cos() * 1.25, b.sin() * 1.25, a.sin() * b.cos() * 0.55 + 0.45)
            }
            "shockwave" => {
                let a = rng.range(0.0, std::f32::consts::TAU);
                origin + Vec3::new(a.cos() * 0.25, 0.05, a.sin() * 0.25)
            }
            "burst" => origin + Vec3::new(rng.range(-1.0, 1.0),
                rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)).normalize() * 0.16,
            _ => origin + u * rng.range(-0.08, 0.08) + v * rng.range(-0.08, 0.08),
        };
        let vel = if emitter.preset == "burst" {
            // Radial shell, slightly up-biased so sparks fountain.
            let d = Vec3::new(rng.range(-1.0, 1.0), rng.range(-0.55, 1.0),
                              rng.range(-1.0, 1.0)).normalize();
            d * emitter.speed * rng.range(0.45, 1.25)
        } else if emitter.preset == "shockwave" {
            let radial = Vec3::new(start.x - origin.x, 0.0, start.z - origin.z).normalize();
            radial * emitter.speed * rng.range(0.7, 1.25) + Vec3::new(0.0, rng.range(0.6, 2.0), 0.0)
        } else if emitter.preset == "void_portal" {
            // Spiral inward/upward around portal center.
            let rel = start - origin;
            Vec3::new(-rel.y, rel.x, 0.0).normalize() * emitter.speed + Vec3::new(0.0, 0.25, 0.35)
        } else {
            vel_dir * emitter.speed * rng.range(0.55, 1.3)
        };
        P { pos: start, vel, age: -birth, life,
            size: emitter.size * rng.range(0.6, 1.7),
            phase: rng.range(0.0, std::f32::consts::TAU), core: i % 3 == 0 }
    }).collect();

    let dt = 1.0 / 120.0;
    let steps = ((t.max(0.0)) / dt).round() as i32;
    for step in 0..steps {
        let now = step as f32 * dt;
        for p in &mut parts {
            p.age += dt;
            if p.age < 0.0 || p.age > p.life { continue; }
            // Turbulence: deterministic sinusoidal curl-ish field.
            let turb = Vec3::new(
                (now * 3.1 + p.phase).sin(),
                (now * 2.3 + p.phase * 1.7).cos() * 0.6,
                (now * 2.7 + p.phase * 0.6).sin(),
            ) * emitter.turbulence;
            p.vel = p.vel + (Vec3::new(0.0, emitter.gravity, 0.0) + turb) * dt;
            p.vel = p.vel * (1.0 - emitter.drag * dt).max(0.0); // drag
            p.pos = p.pos + p.vel * dt;
            // Floor collision: bounce with energy loss.
            if p.pos.y < 0.03 {
                p.pos.y = 0.03;
                if p.vel.y < 0.0 { p.vel.y = -p.vel.y * 0.45; }
                p.vel.x *= 0.82; p.vel.z *= 0.82;
            }
        }
    }
    parts.iter().filter(|p| p.age >= 0.0 && p.age <= p.life).map(|p| {
        let frac = 1.0 - p.age / p.life;
        Particle { pos: p.pos, vel: p.vel,
            size: p.size * (0.35 + 0.65 * frac),
            life: frac,
            color: if p.core { emitter.core_color } else { emitter.color } }
    }).collect()
}

fn glow(color: Color) -> Material { glow_alpha(color, 0.55, 0.55) }

/// Emissive translucent material for event VFX (A8): alpha and
/// emissive strength authored per particle/ring so effects fade
/// out and feed the Step 7 bloom pass instead of hard-popping.
fn glow_alpha(color: Color, alpha: f32, emissive: f32) -> Material {
    let mut m = Material::shiny(color);
    m.emissive = color.scaled(emissive);
    m.alpha = alpha.clamp(0.0, 1.0);
    m
}

/// Build a renderable VFX node: particles as emissive billboards
/// (low-poly spheres) + preset signature geometry (rings, beam
/// core, lightning bolts, shield shell rings).
pub fn build_vfx_node(preset: &str, seed: u64, t: f32, origin: Vec3) -> Result<Node, String> {
    build_vfx_node_tinted(preset, seed, t, origin, None, 1.0)
}

/// Timeline preset with authored color/power (A8 studio.vfx
/// trailing args). `tint` replaces preset color; core is the
/// tint lightened toward white. Power scales count/speed/size.
pub fn build_vfx_node_tinted(preset: &str, seed: u64, t: f32, origin: Vec3,
                             tint: Option<Color>, power: f32)
                             -> Result<Node, String> {
    let mut emitter = Emitter::preset(preset)?;
    if let Some(c) = tint {
        emitter.color = c;
        emitter.core_color = Color::rgb(
            c.r + (1.0 - c.r) * 0.65, c.g + (1.0 - c.g) * 0.65,
            c.b + (1.0 - c.b) * 0.65);
    }
    let power = power.clamp(0.1, 3.0);
    emitter.count = (emitter.count as f32 * power) as usize;
    emitter.speed *= 0.7 + 0.5 * power;
    emitter.size *= 0.8 + 0.35 * power;
    let mut root = Node::new(&format!("VFX_{preset}"));
    let particles = simulate(&emitter, seed, t, origin);
    for (i, p) in particles.iter().enumerate() {
        root.children.push(Node::new(&format!("Particle{i}"))
            .with_mesh(Mesh::sphere(p.size * 0.62, 10, 7), glow(p.color)).at(p.pos)); // VQ3.5 smaller, faces clear
    }
    let grow = (t / emitter.lifetime).clamp(0.15, 1.0);
    // VQ3.5: signature rings thinner so faces stay readable.
    let ring_scale = 0.62;
    match preset {
        "void_portal" => {
            for (i, (r, tube)) in [(1.25f32, 0.07f32 * ring_scale), (0.95, 0.05 * ring_scale), (0.62, 0.04 * ring_scale)].iter().enumerate() {
                let ring = Node::new(&format!("PortalRing{i}"))
                    .with_mesh(Mesh::torus(r * grow, *tube, 56, 8),
                               glow(if i == 1 { emitter.core_color } else { emitter.color }))
                    .at(origin).rotated(Quat::from_euler(0.12, 0.25, t * (0.6 + i as f32 * 0.35)));
                root.children.push(ring);
            }
        }
        "energy_shield" => {
            for i in 0..3 {
                let ring = Node::new(&format!("ShieldRing{i}"))
                    .with_mesh(Mesh::torus(1.28 * grow, 0.035 * ring_scale, 56, 8), glow(emitter.color))
                    .at(origin + Vec3::new(0.0, 0.0, 0.45))
                    .rotated(Quat::from_euler(i as f32 * 1.05, i as f32 * 0.7, t * 0.8));
                root.children.push(ring);
            }
        }
        "shockwave" => {
            let ring = Node::new("ShockRing")
                .with_mesh(Mesh::torus(0.4 + grow * 2.3, 0.06, 64, 8), glow(emitter.color))
                .at(Vec3::new(origin.x, 0.10, origin.z))
                .rotated(Quat::from_euler(std::f32::consts::FRAC_PI_2, 0.0, 0.0));
            root.children.push(ring);
        }
        "energy_beam" => {
            let len = 3.4 * grow;
            let mut beam = Node::new("BeamCore")
                .with_mesh(Mesh::cylinder(0.11, len, 18), glow(emitter.core_color))
                .at(origin + Vec3::new(len * 0.5, 0.2, 0.0));
            beam.transform.rotation = Quat::from_euler(0.0, 0.0, -std::f32::consts::FRAC_PI_2 + 0.12);
            root.children.push(beam);
            let mut halo = Node::new("BeamHalo")
                .with_mesh(Mesh::cylinder(0.24, len, 18), glow(emitter.color))
                .at(origin + Vec3::new(len * 0.5, 0.2, 0.0));
            halo.transform.rotation = Quat::from_euler(0.0, 0.0, -std::f32::consts::FRAC_PI_2 + 0.12);
            root.children.push(halo);
        }
        "lightning" => {
            // Jagged bolt: deterministic segments from origin downward.
            let mut rng = Rng(seed ^ 0xABCDEF);
            let mut p = origin + Vec3::new(0.0, 1.9, 0.0);
            for i in 0..9 {
                let next = p + Vec3::new(rng.range(-0.34, 0.34), -0.42, rng.range(-0.15, 0.15));
                let mid = (p + next) * 0.5;
                let len = (next - p).length();
                let mut seg_node = Node::new(&format!("Bolt{i}"))
                    .with_mesh(Mesh::cylinder(0.035, len, 8), glow(emitter.core_color)).at(mid);
                let d = (next - p).normalize();
                seg_node.transform.rotation = Quat::from_euler(d.z.atan2(-d.y), 0.0, (-d.x).atan2(-d.y));
                root.children.push(seg_node);
                p = next;
            }
        }
        "solar_sword" => {
            // Arc trail ring around the blade swing.
            let ring = Node::new("SwordTrail")
                .with_mesh(Mesh::torus(1.15 * grow, 0.05 * ring_scale, 56, 8), glow(emitter.color))
                .at(origin).rotated(Quat::from_euler(0.5, 0.3, t * 1.4));
            root.children.push(ring);
        }
        _ => {}
    }
    Ok(root)
}

// ------------------------------------------------------------ A8 events

/// One clip-event effect authored in Killer (roadmap A8):
/// `hero.event(clip, time, kind [, part [, color [, power]]])`.
/// The CLI resolves the part anchor at the event moment and calls
/// [`build_event_node`] per movie frame; posters never see events.
#[derive(Clone, Debug, PartialEq)]
pub struct FxSpec {
    /// "burst" | "shockwave" | "trail".
    pub kind: String,
    pub color: Color,
    pub core_color: Color,
    /// Scales count / speed / radius / size. Validated 0.1..=3.
    pub power: f32,
    pub seed: u64,
}

/// How long an event effect lives after its clip moment (seconds).
pub fn fx_duration(kind: &str) -> Option<f32> {
    Some(match kind {
        "burst" => 1.2,
        "shockwave" => 0.8,
        "trail" => 0.6,
        _ => return None,
    })
}

fn spark_nodes(root: &mut Node, particles: &[Particle], alpha: f32) {
    for (i, p) in particles.iter().enumerate() {
        root.children.push(Node::new(&format!("Spark{i}"))
            .with_mesh(Mesh::sphere(p.size * 0.62, 10, 7),
                       glow_alpha(p.color, alpha * p.life, 1.0))
            .at(p.pos));
    }
}

/// Build one event effect at `age` seconds after its clip moment.
/// `origin` is the anchored part's world position captured when
/// the event fired (burst/shockwave stay where they ignited).
/// `history` is the anchored part's recent world positions as
/// (age_seconds, pos), newest first, for the trail ribbon.
/// Age outside `0..=fx_duration` yields an empty node.
pub fn build_event_node(spec: &FxSpec, age: f32, origin: Vec3,
                        history: &[(f32, Vec3)]) -> Node {
    let mut root = Node::new(&format!("VFX_event_{}", spec.kind));
    let Some(dur) = fx_duration(&spec.kind) else { return root };
    if !(0.0..=dur).contains(&age) { return root; }
    let power = spec.power.clamp(0.1, 3.0);
    let u = age / dur;
    match spec.kind.as_str() {
        "burst" => {
            let mut e = Emitter::preset("burst").unwrap();
            e.color = spec.color;
            e.core_color = spec.core_color;
            e.count = (130.0 * power) as usize;
            e.speed *= 0.7 + 0.5 * power;
            e.size *= 0.8 + 0.35 * power;
            let particles = simulate(&e, spec.seed, age, origin);
            spark_nodes(&mut root, &particles, 0.8);
            // Core flash: bright sphere collapsing in the first
            // quarter second, the ignition pop bloom catches.
            if age < 0.28 {
                let f = 1.0 - age / 0.28;
                root.children.push(Node::new("BurstFlash")
                    .with_mesh(Mesh::sphere((0.10 + 0.30 * (1.0 - f)) * power, 18, 12),
                               glow_alpha(spec.core_color, 0.5 * f, 1.8))
                    .at(origin));
            }
        }
        "shockwave" => {
            // Impact ring facing the camera (torus rotated out of
            // its flat XZ plane), expanding ease-out and fading,
            // plus a delayed inner ring and radial sparks.
            for (i, delay) in [0.0f32, 0.14].iter().enumerate() {
                let local = ((age - delay) / (dur - delay)).clamp(0.0, 1.0);
                if age < *delay { continue; }
                let ease = 1.0 - (1.0 - local) * (1.0 - local);
                let radius = (0.18 + 1.55 * ease) * power;
                let tube = 0.05 * (1.0 - local) + 0.01;
                let color = if i == 0 { spec.color } else { spec.core_color };
                root.children.push(Node::new(&format!("ShockRing{i}"))
                    .with_mesh(Mesh::torus(radius, tube, 64, 8),
                               glow_alpha(color, (if i == 0 { 0.75 } else { 0.45 }) * (1.0 - local), 1.4))
                    .at(origin)
                    .rotated(Quat::from_euler(std::f32::consts::FRAC_PI_2, 0.0, 0.0)));
            }
            let mut e = Emitter::preset("shockwave").unwrap();
            e.color = spec.color;
            e.core_color = spec.core_color;
            e.count = (70.0 * power) as usize;
            e.speed *= power;
            e.lifetime = dur;
            let particles = simulate(&e, spec.seed, age, origin);
            spark_nodes(&mut root, &particles, 0.85);
        }
        "trail" => {
            // Afterimage ribbon: fading ghost spheres at the part's
            // recent positions plus speed streaks between them.
            // Older = smaller + more transparent, so the fist
            // leaves a comet tail instead of a dotted line.
            let window = 0.38;
            let pts: Vec<(f32, Vec3)> = history.iter().copied()
                .filter(|(a, _)| *a <= window).collect();
            for (i, (a, pos)) in pts.iter().enumerate() {
                let f = 1.0 - a / window;
                if f <= 0.02 { continue; }
                root.children.push(Node::new(&format!("TrailGhost{i}"))
                    .with_mesh(Mesh::sphere(0.21 * power * (0.35 + 0.65 * f), 14, 10),
                               glow_alpha(spec.core_color, 0.5 * f * (1.0 - u * 0.5), 1.4))
                    .at(*pos));
                if let Some((_, next)) = pts.get(i + 1) {
                    let d = *pos - *next;
                    let len = d.length();
                    if len > 0.02 {
                        let dir = d.normalize();
                        let axis = Vec3::Y.cross(dir);
                        let rot = if axis.length() < 1e-4 {
                            Quat::IDENTITY
                        } else {
                            Quat::from_axis_angle(axis,
                                Vec3::Y.dot(dir).clamp(-1.0, 1.0).acos())
                        };
                        root.children.push(Node::new(&format!("TrailStreak{i}"))
                            .with_mesh(Mesh::cylinder(0.07 * power * f, len, 8),
                                       glow_alpha(spec.core_color, 0.55 * f, 1.5))
                            .at((*pos + *next) * 0.5).rotated(rot));
                    }
                }
            }
        }
        _ => {}
    }
    root
}

/// Continuous energy emitter anchored to a part (roadmap A8):
/// `hero.emitter(part, "energy", rate, life, spread [, color])`.
/// Particles cycle deterministically on global movie time — each
/// spark's age is a fixed phase of `t`, integrated in closed form
/// with drag + buoyancy — so there is no respawn pop at segment
/// boundaries and the same frame always renders identically.
pub fn build_emitter_node(origin: Vec3, t: f32, rate: f32, life: f32,
                          spread: f32, color: Color, core: Color,
                          seed: u64) -> Node {
    let mut root = Node::new("VFX_emitter");
    let life = life.clamp(0.2, 4.0);
    let count = (rate * life).clamp(4.0, 240.0) as usize;
    let mut rng = Rng(seed ^ 0x51ED270B);
    // Per-particle constants drawn once from the seed.
    let seeds: Vec<(f32, Vec3, Vec3, f32, bool)> = (0..count).map(|i| {
        let phase = i as f32 / count as f32;
        let vel = Vec3::new(rng.range(-spread, spread),
                            rng.range(0.75, 1.5),
                            rng.range(-spread, spread)) * 1.35;
        // Spawn on a disc around the anchor so sparks rise around
        // the body instead of a column through the face.
        let a = rng.range(0.0, std::f32::consts::TAU);
        let r = rng.range(0.15, 0.5);
        let offset = Vec3::new(a.cos() * r, rng.range(-0.25, 0.1), a.sin() * r * 0.6);
        (phase, vel, offset, rng.range(0.018, 0.042), i % 3 == 0)
    }).collect();
    let drag = 0.85f32;
    let buoy = 0.9f32; // energy rises
    for (i, (phase, v0, offset, size, is_core)) in seeds.iter().enumerate() {
        let age = ((t / life + phase) % 1.0) * life;
        // Closed form: v' = -drag*v + buoy (y only).
        let e = (-drag * age).exp();
        let drift = (1.0 - e) / drag;
        let pos = origin + *offset + Vec3::new(
            v0.x * drift,
            v0.y * drift + buoy * (age - drift) / drag,
            v0.z * drift);
        if pos.y < 0.03 { continue; }
        let fade = (std::f32::consts::PI * age / life).sin().max(0.0);
        root.children.push(Node::new(&format!("EmitSpark{i}"))
            .with_mesh(Mesh::sphere(size * (0.4 + 0.6 * fade), 10, 7),
                       glow_alpha(if *is_core { core } else { color },
                                  0.65 * fade, 1.1))
            .at(pos));
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vfx_deterministic_and_lifecycle() {
        for preset in PRESETS {
            let e = Emitter::preset(preset).unwrap();
            let a = simulate(&e, 42, 0.8, Vec3::new(0.0, 1.5, 0.0));
            let b = simulate(&e, 42, 0.8, Vec3::new(0.0, 1.5, 0.0));
            assert_eq!(a, b, "{preset} must be deterministic");
            assert!(!a.is_empty(), "{preset} alive at 0.8s");
            assert!(a.iter().all(|p| p.pos.y >= 0.02), "{preset} floor collision");
            assert!(a.iter().all(|p| p.life > 0.0 && p.life <= 1.0));
            let c = simulate(&e, 43, 0.8, Vec3::new(0.0, 1.5, 0.0));
            assert_ne!(a, c, "{preset} seed changes particles");
            let late = simulate(&e, 42, 30.0, Vec3::new(0.0, 1.5, 0.0));
            assert!(late.is_empty(), "{preset} expires");
            let node = build_vfx_node(preset, 7, 0.8, Vec3::new(0.0, 1.5, 0.0)).unwrap();
            assert!(node.count_nodes() > 20, "{preset} node");
        }
        assert!(Emitter::preset("nope").is_err());
        assert!(build_vfx_node("nope", 1, 0.5, Vec3::ZERO).is_err());
    }

    #[test]
    fn event_fx_burst_shockwave_trail() {
        let spec = |kind: &str| FxSpec { kind: kind.into(),
            color: Color::rgb(0.1, 0.55, 1.0),
            core_color: Color::rgb(0.85, 0.95, 1.0), power: 1.2, seed: 7 };
        // Durations + unknown kind.
        assert_eq!(fx_duration("burst"), Some(1.2));
        assert_eq!(fx_duration("shockwave"), Some(0.8));
        assert_eq!(fx_duration("trail"), Some(0.6));
        assert_eq!(fx_duration("nope"), None);
        // Burst: sparks alive mid-life, deterministic, gone after.
        let origin = Vec3::new(0.0, 2.0, 0.0);
        let a = build_event_node(&spec("burst"), 0.35, origin, &[]);
        let b = build_event_node(&spec("burst"), 0.35, origin, &[]);
        assert!(a.count_nodes() > 40, "burst sparks {}", a.count_nodes());
        assert_eq!(a.count_nodes(), b.count_nodes());
        let pa: Vec<Vec3> = a.children.iter().map(|n| n.transform.position).collect();
        let pb: Vec<Vec3> = b.children.iter().map(|n| n.transform.position).collect();
        assert_eq!(pa, pb, "burst deterministic");
        assert!(a.children.iter().any(|n| n.transform.position.y > 2.3),
                "burst fountains upward");
        assert_eq!(build_event_node(&spec("burst"), 5.0, origin, &[]).count_nodes(), 1);
        assert_eq!(build_event_node(&spec("burst"), -0.1, origin, &[]).count_nodes(), 1);
        // Shockwave ring expands and fades with age.
        let ring_r = |age: f32| {
            let n = build_event_node(&spec("shockwave"), age, origin, &[]);
            let ring = n.find("ShockRing0").expect("ring");
            (ring.mesh.as_ref().unwrap().positions.iter()
                .map(|v| (v.x * v.x + v.z * v.z).sqrt())
                .fold(0.0f32, f32::max), ring.material.as_ref().unwrap().alpha)
        };
        let (r0, a0) = ring_r(0.1);
        let (r1, a1) = ring_r(0.6);
        assert!(r1 > r0 * 1.8, "ring expands {r0} -> {r1}");
        assert!(a1 < a0, "ring fades {a0} -> {a1}");
        // Trail needs history; ghosts fade with sample age.
        assert_eq!(build_event_node(&spec("trail"), 0.1, origin, &[]).count_nodes(), 1);
        let hist: Vec<(f32, Vec3)> = (0..8).map(|i| {
            (i as f32 * 0.04, Vec3::new(i as f32 * -0.22, 2.0, 0.3))
        }).collect();
        let trail = build_event_node(&spec("trail"), 0.1, origin, &hist);
        assert!(trail.find("TrailGhost0").is_some());
        assert!(trail.find("TrailStreak0").is_some(), "speed streaks");
        let g0 = trail.find("TrailGhost0").unwrap().material.as_ref().unwrap().alpha;
        let g5 = trail.find("TrailGhost5").unwrap().material.as_ref().unwrap().alpha;
        assert!(g0 > g5, "trail fades {g0} > {g5}");
        // Emitter: continuous, deterministic, phase wraps cleanly.
        let e1 = build_emitter_node(origin, 1.37, 60.0, 1.1, 0.5,
            Color::rgb(0.1, 0.55, 1.0), Color::rgb(0.9, 0.97, 1.0), 3);
        let e2 = build_emitter_node(origin, 1.37 + 1.1, 60.0, 1.1, 0.5,
            Color::rgb(0.1, 0.55, 1.0), Color::rgb(0.9, 0.97, 1.0), 3);
        assert!(e1.count_nodes() > 30, "emitter sparks {}", e1.count_nodes());
        assert_eq!(e1.count_nodes(), e2.count_nodes(), "emitter period = life");
    }

    #[test]
    fn vfx_gravity_and_motion() {
        let e = Emitter::preset("shockwave").unwrap();
        let early = simulate(&e, 9, 0.25, Vec3::ZERO);
        let later = simulate(&e, 9, 0.9, Vec3::ZERO);
        let spread = |ps: &[Particle]| ps.iter()
            .map(|p| (p.pos.x * p.pos.x + p.pos.z * p.pos.z).sqrt())
            .fold(0.0f32, f32::max);
        assert!(spread(&later) > spread(&early), "shockwave expands");
    }
}
