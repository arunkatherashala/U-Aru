//! Hair simulation with strand dynamics, forces, and collisions.
//!
//! Each hair is a chain of segments connected by constraints.
//! Gravity and wind push the strand; collisions with geometry and other strands repel it.
//! All results are deterministic: same calls in same order yield identical bits.

use glam::Vec3;

/// A single segment in a hair strand.
#[derive(Clone, Debug)]
pub struct StrandSegment {
    /// Current position in world space.
    pub pos: Vec3,
    /// Previous position (for Verlet integration).
    pub prev_pos: Vec3,
    /// Segment velocity (derived from pos and prev_pos).
    pub vel: Vec3,
    /// Mass of this segment.
    pub mass: f32,
    /// Damping factor (0 = no damping, 1 = full damping).
    pub damping: f32,
}

/// A complete hair strand made of linked segments.
#[derive(Clone, Debug)]
pub struct Strand {
    /// Segments along the strand from root to tip.
    pub segments: Vec<StrandSegment>,
    /// Rest distance between adjacent segments.
    pub rest_distance: f32,
    /// Bend stiffness between segments.
    pub bend_stiffness: f32,
    /// Whether the root is pinned (usually true).
    pub pinned: bool,
    /// Custom material identifier for per-strand properties.
    pub material_id: u32,
    /// Cache frame number for playback.
    pub cache_frame: u32,
}

/// Hair collision handling with geometry.
#[derive(Clone, Debug)]
pub struct HairCollider {
    /// Bounding sphere center.
    pub center: Vec3,
    /// Bounding sphere radius.
    pub radius: f32,
    /// Friction coefficient.
    pub friction: f32,
    /// Whether this collider is active.
    pub active: bool,
}

/// Main hair simulation system.
pub struct HairSimulator {
    /// All strands in the simulation.
    pub strands: Vec<Strand>,
    /// Gravity acceleration vector.
    pub gravity: Vec3,
    /// Wind force vector.
    pub wind: Vec3,
    /// Collision objects for hair-geometry interaction.
    pub colliders: Vec<HairCollider>,
    /// Strand-to-strand collision radius multiplier.
    pub collision_radius: f32,
    /// Simulation time step.
    pub dt: f32,
    /// Constraint solver iterations per step.
    pub iterations: u32,
    /// Cached strand data for playback.
    cache: Vec<Vec<Vec3>>,
}

impl Default for HairSimulator {
    fn default() -> Self {
        HairSimulator {
            strands: Vec::new(),
            gravity: Vec3::new(0.0, -9.81, 0.0),
            wind: Vec3::ZERO,
            colliders: Vec::new(),
            collision_radius: 0.001,
            dt: 1.0 / 120.0,
            iterations: 3,
            cache: Vec::new(),
        }
    }
}

impl HairSimulator {
    /// Create a new hair simulator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a strand to the simulation.
    pub fn add_strand(&mut self, strand: Strand) -> usize {
        let idx = self.strands.len();
        self.strands.push(strand);
        idx
    }

    /// Remove a strand by index.
    pub fn remove_strand(&mut self, idx: usize) {
        if idx < self.strands.len() {
            self.strands.remove(idx);
        }
    }

    /// Add a collision object for hair-geometry interactions.
    pub fn add_collider(&mut self, collider: HairCollider) -> usize {
        let idx = self.colliders.len();
        self.colliders.push(collider);
        idx
    }

    /// Set global gravity acceleration.
    pub fn set_gravity(&mut self, g: Vec3) {
        self.gravity = g;
    }

    /// Set global wind force.
    pub fn set_wind(&mut self, w: Vec3) {
        self.wind = w;
    }

    /// Step the simulation forward by dt.
    pub fn step(&mut self) {
        self.apply_forces();
        self.resolve_constraints();
        self.resolve_collisions();
    }

    /// Apply forces (gravity, wind) to all segments.
    fn apply_forces(&mut self) {
        for strand in &mut self.strands {
            for segment in &mut strand.segments {
                // Store previous position for Verlet integration.
                segment.prev_pos = segment.pos;

                // Apply forces: gravity + wind.
                let accel = (self.gravity + self.wind / segment.mass) * self.dt;
                segment.vel = segment.vel * (1.0 - segment.damping) + accel;
                segment.pos += segment.vel * self.dt;
            }
        }
    }

    /// Resolve distance constraints between adjacent segments.
    fn resolve_constraints(&mut self) {
        for _ in 0..self.iterations {
            for strand in &mut self.strands {
                for i in 0..strand.segments.len().saturating_sub(1) {
                    let d = strand.segments[i + 1].pos - strand.segments[i].pos;
                    let dist = d.length();
                    let delta = strand.rest_distance - dist;

                    if dist > 0.0 && delta.abs() > 1e-6 {
                        let correction = d.normalize() * delta * 0.5;
                        strand.segments[i].pos -= correction;
                        strand.segments[i + 1].pos += correction;
                    }
                }

                // Apply bend constraint if present.
                if strand.bend_stiffness > 0.0 && strand.segments.len() >= 3 {
                    for i in 1..strand.segments.len().saturating_sub(1) {
                        let v1 = (strand.segments[i].pos - strand.segments[i - 1].pos).normalize();
                        let v2 = (strand.segments[i + 1].pos - strand.segments[i].pos).normalize();
                        let dot = v1.dot(v2).clamp(-1.0, 1.0);
                        let angle = dot.acos();

                        if angle.abs() > 0.01 {
                            let axis = v1.cross(v2).normalize();
                            let correction = angle * strand.bend_stiffness * 0.1;
                            strand.segments[i].pos -=
                                axis.cross(v1).normalize() * correction;
                        }
                    }
                }

                // Keep root pinned if enabled.
                if strand.pinned && !strand.segments.is_empty() {
                    strand.segments[0].vel = Vec3::ZERO;
                }
            }
        }
    }

    /// Handle collisions with geometry and strand-to-strand.
    fn resolve_collisions(&mut self) {
        // Hair-geometry collisions.
        for strand in &mut self.strands {
            for segment in &mut strand.segments {
                for collider in &self.colliders {
                    if !collider.active {
                        continue;
                    }
                    let delta = segment.pos - collider.center;
                    let dist = delta.length();
                    let threshold = collider.radius + self.collision_radius;

                    if dist < threshold && dist > 0.0 {
                        let normal = delta / dist;
                        segment.pos = collider.center + normal * threshold;
                        segment.vel = segment.vel * (1.0 - collider.friction);
                    }
                }
            }
        }

        // Strand-to-strand collisions.
        let count = self.strands.len();
        for i in 0..count {
            for j in (i + 1)..count {
                for si in 0..self.strands[i].segments.len() {
                    for sj in 0..self.strands[j].segments.len() {
                        let p1 = self.strands[i].segments[si].pos;
                        let p2 = self.strands[j].segments[sj].pos;
                        let delta = p2 - p1;
                        let dist = delta.length();
                        let threshold = self.collision_radius * 2.0;

                        if dist < threshold && dist > 0.0 {
                            let normal = delta / dist;
                            let push = (threshold - dist) * 0.5;
                            self.strands[i].segments[si].pos -= normal * push;
                            self.strands[j].segments[sj].pos += normal * push;
                        }
                    }
                }
            }
        }
    }

    /// Cache current strand state for playback.
    pub fn cache_frame(&mut self) {
        self.cache.clear();
        for strand in &self.strands {
            let positions = strand.segments.iter().map(|s| s.pos).collect();
            self.cache.push(positions);
        }
    }

    /// Play back a cached frame.
    pub fn play_cache(&mut self, frame: u32) {
        if (frame as usize) < self.cache.len() {
            for (strand_idx, strand) in self.strands.iter_mut().enumerate() {
                if strand_idx < self.cache.len() {
                    for (seg_idx, pos) in self.cache[strand_idx].iter().enumerate() {
                        if seg_idx < strand.segments.len() {
                            strand.segments[seg_idx].pos = *pos;
                        }
                    }
                }
            }
        }
    }

    /// Check if all data is finite (no NaN or Inf).
    pub fn is_finite(&self) -> bool {
        for strand in &self.strands {
            for segment in &strand.segments {
                if !segment.pos.is_finite() || !segment.vel.is_finite() {
                    return false;
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hair_simulator_creation() {
        let sim = HairSimulator::new();
        assert_eq!(sim.strands.len(), 0);
        assert_eq!(sim.colliders.len(), 0);
        assert_eq!(sim.dt, 1.0 / 120.0);
    }

    #[test]
    fn test_add_strand() {
        let mut sim = HairSimulator::new();
        let seg = StrandSegment {
            pos: Vec3::ZERO,
            prev_pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.1,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: true,
            material_id: 0,
            cache_frame: 0,
        };
        let idx = sim.add_strand(strand);
        assert_eq!(idx, 0);
        assert_eq!(sim.strands.len(), 1);
    }

    #[test]
    fn test_remove_strand() {
        let mut sim = HairSimulator::new();
        let strand = Strand {
            segments: vec![],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: true,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand.clone());
        sim.add_strand(strand);
        assert_eq!(sim.strands.len(), 2);
        sim.remove_strand(0);
        assert_eq!(sim.strands.len(), 1);
    }

    #[test]
    fn test_add_collider() {
        let mut sim = HairSimulator::new();
        let collider = HairCollider {
            center: Vec3::ZERO,
            radius: 0.5,
            friction: 0.5,
            active: true,
        };
        let idx = sim.add_collider(collider);
        assert_eq!(idx, 0);
        assert_eq!(sim.colliders.len(), 1);
    }

    #[test]
    fn test_set_gravity() {
        let mut sim = HairSimulator::new();
        let g = Vec3::new(0.0, -20.0, 0.0);
        sim.set_gravity(g);
        assert_eq!(sim.gravity, g);
    }

    #[test]
    fn test_set_wind() {
        let mut sim = HairSimulator::new();
        let w = Vec3::new(5.0, 0.0, 0.0);
        sim.set_wind(w);
        assert_eq!(sim.wind, w);
    }

    #[test]
    fn test_gravity_pulls_strand_down() {
        let mut sim = HairSimulator::new();
        let seg = StrandSegment {
            pos: Vec3::new(0.0, 1.0, 0.0),
            prev_pos: Vec3::new(0.0, 1.0, 0.0),
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);
        sim.set_gravity(Vec3::new(0.0, -9.81, 0.0));

        let initial_y = sim.strands[0].segments[0].pos.y;
        sim.step();
        let final_y = sim.strands[0].segments[0].pos.y;

        assert!(final_y < initial_y, "Gravity should pull strand downward");
    }

    #[test]
    fn test_pinned_strand_does_not_move() {
        let mut sim = HairSimulator::new();
        let initial_pos = Vec3::new(0.0, 1.0, 0.0);
        let seg = StrandSegment {
            pos: initial_pos,
            prev_pos: initial_pos,
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: true,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);
        sim.set_gravity(Vec3::new(0.0, -9.81, 0.0));

        sim.step();
        assert_eq!(sim.strands[0].segments[0].pos, initial_pos);
    }

    #[test]
    fn test_hair_collider_repels_strand() {
        let mut sim = HairSimulator::new();
        let seg = StrandSegment {
            pos: Vec3::ZERO,
            prev_pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);

        let collider = HairCollider {
            center: Vec3::ZERO,
            radius: 0.1,
            friction: 0.0,
            active: true,
        };
        sim.add_collider(collider);
        sim.collision_radius = 0.01;

        // Position segment inside collider.
        sim.strands[0].segments[0].pos = Vec3::new(0.05, 0.0, 0.0);
        sim.resolve_collisions();

        // Should be pushed out.
        let dist = sim.strands[0].segments[0].pos.length();
        assert!(dist > 0.1, "Segment should be pushed outside collider");
    }

    #[test]
    fn test_cache_and_playback() {
        let mut sim = HairSimulator::new();
        let seg = StrandSegment {
            pos: Vec3::new(0.0, 1.0, 0.0),
            prev_pos: Vec3::new(0.0, 1.0, 0.0),
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);

        sim.cache_frame();
        assert_eq!(sim.cache.len(), 1);

        sim.strands[0].segments[0].pos = Vec3::new(1.0, 2.0, 3.0);
        sim.play_cache(0);

        assert_eq!(sim.strands[0].segments[0].pos, Vec3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn test_deterministic_simulation() {
        let mut sim1 = HairSimulator::new();
        let mut sim2 = HairSimulator::new();

        let seg = StrandSegment {
            pos: Vec3::new(0.0, 1.0, 0.0),
            prev_pos: Vec3::new(0.0, 1.0, 0.0),
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.1,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };

        sim1.add_strand(strand.clone());
        sim2.add_strand(strand);

        for _ in 0..10 {
            sim1.step();
            sim2.step();
        }

        assert_eq!(sim1.strands[0].segments[0].pos, sim2.strands[0].segments[0].pos);
    }

    #[test]
    fn test_is_finite() {
        let mut sim = HairSimulator::new();
        let seg = StrandSegment {
            pos: Vec3::new(0.0, 1.0, 0.0),
            prev_pos: Vec3::new(0.0, 1.0, 0.0),
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);

        assert!(sim.is_finite());
    }

    #[test]
    fn test_multiple_strands() {
        let mut sim = HairSimulator::new();
        for _ in 0..10 {
            let seg = StrandSegment {
                pos: Vec3::new(0.0, 1.0, 0.0),
                prev_pos: Vec3::new(0.0, 1.0, 0.0),
                vel: Vec3::ZERO,
                mass: 1.0,
                damping: 0.1,
            };
            let strand = Strand {
                segments: vec![seg],
                rest_distance: 0.1,
                bend_stiffness: 1.0,
                pinned: false,
                material_id: 0,
                cache_frame: 0,
            };
            sim.add_strand(strand);
        }

        assert_eq!(sim.strands.len(), 10);
        sim.step();
        assert!(sim.is_finite());
    }

    #[test]
    fn test_strand_with_multiple_segments() {
        let mut sim = HairSimulator::new();
        let segs = (0..5)
            .map(|i| StrandSegment {
                pos: Vec3::new(0.0, 1.0 - i as f32 * 0.1, 0.0),
                prev_pos: Vec3::new(0.0, 1.0 - i as f32 * 0.1, 0.0),
                vel: Vec3::ZERO,
                mass: 1.0,
                damping: 0.1,
            })
            .collect();

        let strand = Strand {
            segments: segs,
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };

        sim.add_strand(strand);
        assert_eq!(sim.strands[0].segments.len(), 5);

        for _ in 0..5 {
            sim.step();
        }

        assert!(sim.is_finite());
    }

    #[test]
    fn test_wind_force() {
        let mut sim = HairSimulator::new();
        let seg = StrandSegment {
            pos: Vec3::ZERO,
            prev_pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);
        sim.set_wind(Vec3::new(10.0, 0.0, 0.0));

        sim.step();
        assert!(sim.strands[0].segments[0].pos.x > 0.0);
    }

    #[test]
    fn test_damping_reduces_velocity() {
        let mut sim = HairSimulator::new();
        let seg = StrandSegment {
            pos: Vec3::ZERO,
            prev_pos: Vec3::ZERO,
            vel: Vec3::new(10.0, 0.0, 0.0),
            mass: 1.0,
            damping: 0.5,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);

        let initial_vel = sim.strands[0].segments[0].vel.length();
        sim.step();
        let final_vel = sim.strands[0].segments[0].vel.length();

        assert!(final_vel < initial_vel, "Damping should reduce velocity");
    }

    #[test]
    fn test_constraint_maintains_rest_distance() {
        let mut sim = HairSimulator::new();
        let seg1 = StrandSegment {
            pos: Vec3::ZERO,
            prev_pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.1,
        };
        let seg2 = StrandSegment {
            pos: Vec3::new(0.5, 0.0, 0.0),
            prev_pos: Vec3::new(0.5, 0.0, 0.0),
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.1,
        };
        let strand = Strand {
            segments: vec![seg1, seg2],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: true,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);

        for _ in 0..10 {
            sim.step();
        }

        let dist = (sim.strands[0].segments[1].pos - sim.strands[0].segments[0].pos).length();
        assert!((dist - 0.1).abs() < 0.01, "Should maintain rest distance");
    }

    #[test]
    fn test_strand_to_strand_collision() {
        let mut sim = HairSimulator::new();
        sim.collision_radius = 0.1;

        let seg1 = StrandSegment {
            pos: Vec3::new(0.0, 0.0, 0.0),
            prev_pos: Vec3::new(0.0, 0.0, 0.0),
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand1 = Strand {
            segments: vec![seg1],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };

        let seg2 = StrandSegment {
            pos: Vec3::new(0.05, 0.0, 0.0),
            prev_pos: Vec3::new(0.05, 0.0, 0.0),
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand2 = Strand {
            segments: vec![seg2],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };

        sim.add_strand(strand1);
        sim.add_strand(strand2);

        sim.resolve_collisions();

        let dist = (sim.strands[1].segments[0].pos - sim.strands[0].segments[0].pos).length();
        assert!(dist > 0.05, "Strands should separate on collision");
    }

    #[test]
    fn test_inactive_collider_no_effect() {
        let mut sim = HairSimulator::new();
        let seg = StrandSegment {
            pos: Vec3::ZERO,
            prev_pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 0,
            cache_frame: 0,
        };
        sim.add_strand(strand);

        let collider = HairCollider {
            center: Vec3::ZERO,
            radius: 0.1,
            friction: 0.0,
            active: false,
        };
        sim.add_collider(collider);

        let initial_pos = sim.strands[0].segments[0].pos;
        sim.resolve_collisions();
        assert_eq!(sim.strands[0].segments[0].pos, initial_pos);
    }

    #[test]
    fn test_material_id_per_strand() {
        let mut sim = HairSimulator::new();
        let seg = StrandSegment {
            pos: Vec3::ZERO,
            prev_pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            mass: 1.0,
            damping: 0.0,
        };
        let strand1 = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 1,
            cache_frame: 0,
        };
        let strand2 = Strand {
            segments: vec![seg],
            rest_distance: 0.1,
            bend_stiffness: 1.0,
            pinned: false,
            material_id: 2,
            cache_frame: 0,
        };

        sim.add_strand(strand1);
        sim.add_strand(strand2);

        assert_eq!(sim.strands[0].material_id, 1);
        assert_eq!(sim.strands[1].material_id, 2);
    }
}
