//! Crowds: boids agents (separation/alignment/cohesion + goal), battle
//! formations, gait phase for crowd animation, instanced render data + LOD.
use crate::math::Vec3;

#[derive(Clone, Debug)]
pub struct Agent {
    pub pos: Vec3,
    pub vel: Vec3,
    pub goal: Vec3,
    pub speed: f32,
    pub gait_phase: f32, // 0..1 walk cycle
    pub variant: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Crowd { pub agents: Vec<Agent> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formation { Grid, Line, Circle, Wedge }

pub fn formation_slots(kind: Formation, count: usize, center: Vec3, spacing: f32, facing: Vec3) -> Vec<Vec3> {
    let f = Vec3::new(facing.x, 0.0, facing.z).normalize();
    let r = Vec3::new(-f.z, 0.0, f.x);
    (0..count).map(|i| match kind {
        Formation::Line => center + r * ((i as f32 - (count - 1) as f32 / 2.0) * spacing),
        Formation::Grid => {
            let cols = (count as f32).sqrt().ceil() as usize;
            let (cx, cz) = ((i % cols) as f32, (i / cols) as f32);
            center + r * ((cx - (cols - 1) as f32 / 2.0) * spacing) - f * (cz * spacing)
        }
        Formation::Circle => {
            let a = i as f32 / count as f32 * std::f32::consts::TAU;
            let rad = spacing * count as f32 / std::f32::consts::TAU;
            center + Vec3::new(a.cos() * rad, 0.0, a.sin() * rad)
        }
        Formation::Wedge => {
            let mut row = 0usize; let mut rem = i;
            while rem > row { rem -= row + 1; row += 1; }
            center + r * ((rem as f32 - row as f32 / 2.0) * spacing) - f * (row as f32 * spacing)
        }
    }).collect()
}

impl Crowd {
    pub fn spawn(count: usize, center: Vec3, spacing: f32) -> Self {
        let slots = formation_slots(Formation::Grid, count, center, spacing, Vec3::new(0.0, 0.0, 1.0));
        Self { agents: slots.into_iter().enumerate().map(|(i, p)| Agent {
            pos: p, vel: Vec3::ZERO, goal: p, speed: 1.4, gait_phase: (i % 10) as f32 / 10.0,
            variant: (i % 4) as u32 }).collect() }
    }
    pub fn assign_formation(&mut self, kind: Formation, center: Vec3, spacing: f32, facing: Vec3) {
        let slots = formation_slots(kind, self.agents.len(), center, spacing, facing);
        // greedy nearest-slot assignment avoids crossing paths
        let mut taken = vec![false; slots.len()];
        for a in &mut self.agents {
            let mut best = (f32::MAX, 0);
            for (j, s) in slots.iter().enumerate() {
                if !taken[j] { let d = (a.pos - *s).length(); if d < best.0 { best = (d, j); } }
            }
            taken[best.1] = true;
            a.goal = slots[best.1];
        }
    }
    pub fn step(&mut self, dt: f32) {
        let n = self.agents.len();
        let mut accel = vec![Vec3::ZERO; n];
        for i in 0..n {
            let a = &self.agents[i];
            let to_goal = a.goal - a.pos;
            if to_goal.length() > 0.05 {
                accel[i] = accel[i] + to_goal.normalize() * 2.0;
            }
            for j in 0..n {
                if i == j { continue; }
                let d = a.pos - self.agents[j].pos;
                let dist = d.length();
                if dist > 1e-5 && dist < 0.8 {
                    accel[i] = accel[i] + d.normalize() * ((0.8 - dist) / 0.8 * 3.0); // separation
                }
                if dist < 3.0 {
                    accel[i] = accel[i] + (self.agents[j].vel - a.vel) * 0.05; // alignment
                }
            }
        }
        for i in 0..n {
            let a = &mut self.agents[i];
            a.vel = a.vel + accel[i] * dt;
            let sp = a.vel.length();
            if sp > a.speed { a.vel = a.vel * (a.speed / sp); }
            if (a.goal - a.pos).length() < 0.1 { a.vel = a.vel * 0.8; }
            a.pos = a.pos + a.vel * dt;
            a.pos.y = 0.0;
            // gait: stride length ~0.7m at walk speed
            a.gait_phase = (a.gait_phase + a.vel.length() * dt / 0.7) % 1.0;
        }
    }
    pub fn arrived(&self, tol: f32) -> usize {
        self.agents.iter().filter(|a| (a.goal - a.pos).length() < tol).count()
    }
    /// Instanced render data: (position, yaw, gait_phase, variant, lod 0=full 1=mid 2=far)
    pub fn instances(&self, camera: Vec3) -> Vec<(Vec3, f32, f32, u32, u8)> {
        self.agents.iter().map(|a| {
            let d = (a.pos - camera).length();
            let lod = if d < 15.0 { 0 } else if d < 40.0 { 1 } else { 2 };
            (a.pos, a.vel.x.atan2(a.vel.z), a.gait_phase, a.variant, lod)
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crowd_marches_to_formation() {
        let mut c = Crowd::spawn(24, Vec3::ZERO, 1.0);
        c.assign_formation(Formation::Line, Vec3::new(0.0, 0.0, 10.0), 1.0, Vec3::new(0.0, 0.0, 1.0));
        for _ in 0..600 { c.step(1.0 / 30.0); }
        assert!(c.arrived(0.6) >= 20, "arrived {}", c.arrived(0.6));
        // separation: no two agents on top of each other
        for i in 0..c.agents.len() { for j in i + 1..c.agents.len() {
            assert!((c.agents[i].pos - c.agents[j].pos).length() > 0.15);
        }}
    }
    #[test]
    fn formations_and_lod() {
        for kind in [Formation::Grid, Formation::Line, Formation::Circle, Formation::Wedge] {
            let s = formation_slots(kind, 16, Vec3::ZERO, 1.0, Vec3::new(0.0, 0.0, 1.0));
            assert_eq!(s.len(), 16);
            assert!(s.iter().all(|p| p.y == 0.0));
        }
        let c = Crowd::spawn(4, Vec3::ZERO, 1.0);
        let inst = c.instances(Vec3::new(0.0, 0.0, 100.0));
        assert!(inst.iter().all(|i| i.4 == 2));
    }
}
