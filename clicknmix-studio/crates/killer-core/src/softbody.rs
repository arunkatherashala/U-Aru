//! Soft bodies: mass-spring lattice with XPBD-style distance constraints,
//! ground collision and volume-preservation pressure (jelly fruit, cushions).
use crate::math::Vec3;

#[derive(Clone, Debug)]
pub struct SoftBody {
    pub pos: Vec<Vec3>,
    prev: Vec<Vec3>,
    pub springs: Vec<(usize, usize, f32, f32)>, // a,b,rest,stiffness 0..1
    pub rest_volume: f32,
    pub pressure: f32,
    pub damping: f32,
}

impl SoftBody {
    /// Axis-aligned lattice box, `n` points per side (>=2).
    pub fn lattice(center: Vec3, size: f32, n: usize, stiffness: f32) -> Self {
        let n = n.max(2);
        let mut pos = Vec::new();
        for z in 0..n { for y in 0..n { for x in 0..n {
            let f = |i: usize| (i as f32 / (n - 1) as f32 - 0.5) * size;
            pos.push(center + Vec3::new(f(x), f(y), f(z)));
        }}}
        let idx = |x: usize, y: usize, z: usize| z * n * n + y * n + x;
        let mut springs = Vec::new();
        let mut add = |a: usize, b: usize, k: f32, pos: &[Vec3]| {
            springs.push((a, b, (pos[a] - pos[b]).length(), k));
        };
        for z in 0..n { for y in 0..n { for x in 0..n {
            if x + 1 < n { add(idx(x,y,z), idx(x+1,y,z), stiffness, &pos); }
            if y + 1 < n { add(idx(x,y,z), idx(x,y+1,z), stiffness, &pos); }
            if z + 1 < n { add(idx(x,y,z), idx(x,y,z+1), stiffness, &pos); }
            // shear diagonals
            if x + 1 < n && y + 1 < n { add(idx(x,y,z), idx(x+1,y+1,z), stiffness * 0.6, &pos); }
            if x + 1 < n && z + 1 < n { add(idx(x,y,z), idx(x+1,y,z+1), stiffness * 0.6, &pos); }
            if y + 1 < n && z + 1 < n { add(idx(x,y,z), idx(x,y+1,z+1), stiffness * 0.6, &pos); }
        }}}
        let mut sb = Self { prev: pos.clone(), pos, springs, rest_volume: size * size * size, pressure: 0.5, damping: 0.02 };
        sb.rest_volume = sb.volume().abs().max(1e-6);
        sb
    }

    pub fn center(&self) -> Vec3 {
        self.pos.iter().fold(Vec3::ZERO, |a, p| a + *p) * (1.0 / self.pos.len() as f32)
    }

    /// Signed volume via divergence theorem over convex-hull approx:
    /// sum of tetrahedra from centroid to each spring-free surface quad is
    /// complex; use bounding-box volume of lattice extents (exact at rest).
    pub fn volume(&self) -> f32 {
        let (mut lo, mut hi) = (self.pos[0], self.pos[0]);
        for p in &self.pos {
            lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        (hi.x - lo.x) * (hi.y - lo.y) * (hi.z - lo.z)
    }

    pub fn step(&mut self, dt: f32, gravity: Vec3, ground_y: f32, iterations: usize) {
        let dt = dt.clamp(1e-5, 1.0 / 30.0);
        for i in 0..self.pos.len() {
            let vel = (self.pos[i] - self.prev[i]) * (1.0 - self.damping);
            self.prev[i] = self.pos[i];
            self.pos[i] = self.pos[i] + vel + gravity * (dt * dt);
        }
        for _ in 0..iterations.max(1) {
            for &(a, b, rest, k) in &self.springs {
                let d = self.pos[b] - self.pos[a];
                let len = d.length().max(1e-8);
                let corr = d * ((len - rest) / len * 0.5 * k);
                self.pos[a] = self.pos[a] + corr;
                self.pos[b] = self.pos[b] - corr;
            }
            // pressure: push out from centroid when compressed
            let v = self.volume();
            if v < self.rest_volume {
                let c = self.center();
                let push = ((self.rest_volume / v.max(1e-6)).cbrt() - 1.0) * self.pressure * 0.1;
                for p in &mut self.pos { *p = *p + (*p - c) * push; }
            }
            for p in &mut self.pos { if p.y < ground_y { p.y = ground_y; } }
        }
    }

    pub fn max_stretch(&self) -> f32 {
        self.springs.iter().map(|&(a, b, rest, _)| (self.pos[a] - self.pos[b]).length() / rest)
            .fold(0.0f32, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jelly_drops_and_settles_on_ground() {
        let mut sb = SoftBody::lattice(Vec3::new(0.0, 2.0, 0.0), 1.0, 3, 0.8);
        for _ in 0..240 { sb.step(1.0 / 60.0, Vec3::new(0.0, -9.8, 0.0), 0.0, 8); }
        assert!(sb.pos.iter().all(|p| p.y >= -1e-4));
        assert!(sb.center().y < 1.0, "fell: {}", sb.center().y);
        assert!(sb.max_stretch() < 1.6, "stretch {}", sb.max_stretch());
        assert!(sb.volume() > 0.3, "not flattened to nothing: {}", sb.volume());
    }
    #[test]
    fn stiff_body_keeps_shape_better() {
        let run = |k: f32| {
            let mut sb = SoftBody::lattice(Vec3::new(0.0, 1.5, 0.0), 1.0, 3, k);
            for _ in 0..120 { sb.step(1.0 / 60.0, Vec3::new(0.0, -9.8, 0.0), 0.0, 8); }
            (sb.volume() - 1.0).abs()
        };
        assert!(run(0.95) <= run(0.2) + 0.05);
    }
}
