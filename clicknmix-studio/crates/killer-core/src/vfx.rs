//! Particle VFX engine v1 (Killer 3.0): deterministic seeded
//! simulation — emitter, lifecycle (spawn/update/collide/expire),
//! velocity, gravity, turbulence, floor collision. Same seed +
//! preset + time always yields identical particles (visual
//! regression safe). Presets are reusable, configurable, and
//! timeline-driven from Killer: hero.vfx("solar_sword", seed, t)
//! and studio.vfx("void_portal", x, y, z, seed, t).

use crate::math::{Quat, Vec3};
use crate::scene::{Color, Material, Mesh, Node};

pub const PRESETS: [&str; 6] = ["solar_sword", "void_portal", "lightning",
    "energy_shield", "shockwave", "energy_beam"];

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
            gravity: -1.6, turbulence: 0.7, lifetime: 1.4, size: 0.055,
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
            "energy_beam" => Emitter { count: 120, speed: 5.0, spread: 0.12,
                gravity: 0.0, turbulence: 0.35, lifetime: 0.9, size: 0.05,
                color: Color::rgb(0.62,0.22,1.0), core_color: Color::rgb(0.95,0.85,1.0),
                direction: Vec3::new(1.0, 0.12, 0.0), ..base },
            other => return Err(format!(
                "unknown VFX preset '{other}' (solar_sword|void_portal|lightning|energy_shield|shockwave|energy_beam)")),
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
            _ => origin + u * rng.range(-0.08, 0.08) + v * rng.range(-0.08, 0.08),
        };
        let vel = if emitter.preset == "shockwave" {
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
            p.vel = p.vel * (1.0 - 0.55 * dt); // drag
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

fn glow(color: Color) -> Material {
    let mut m = Material::shiny(color);
    m.emissive = color.scaled(0.55); // VQ3.5: calmer, depth-faded in renderer
    m.alpha = 0.55; // VQ3.9: translucent magic, faces stay readable in motion
    m
}

/// Build a renderable VFX node: particles as emissive billboards
/// (low-poly spheres) + preset signature geometry (rings, beam
/// core, lightning bolts, shield shell rings).
pub fn build_vfx_node(preset: &str, seed: u64, t: f32, origin: Vec3) -> Result<Node, String> {
    let emitter = Emitter::preset(preset)?;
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
