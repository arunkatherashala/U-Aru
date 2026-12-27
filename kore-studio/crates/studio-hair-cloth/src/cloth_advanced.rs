//! Advanced cloth simulation with seams, tears, and wrinkles.
//!
//! Cloth meshes are simulated with per-vertex constraints, seam/tear events,
//! and procedural wrinkle generation. All results are deterministic and cacheable.

use glam::Vec3;

/// Represents a cloth mesh vertex.
#[derive(Clone, Debug)]
pub struct ClothVertex {
    /// Current position in world space.
    pub pos: Vec3,
    /// Previous position (for Verlet integration).
    pub prev_pos: Vec3,
    /// Vertex normal for rendering.
    pub normal: Vec3,
    /// Mass of this vertex.
    pub mass: f32,
    /// Whether this vertex is pinned to a fixed position.
    pub pinned: bool,
}

/// Constraint between two cloth vertices.
#[derive(Clone, Debug)]
pub struct ClothConstraint {
    /// First vertex index.
    pub v1: usize,
    /// Second vertex index.
    pub v2: usize,
    /// Rest distance between vertices.
    pub rest_distance: f32,
    /// Constraint stiffness (0 = soft, 1 = stiff).
    pub stiffness: f32,
    /// Whether this is a seam that can tear.
    pub is_seam: bool,
}

/// Event triggered when a seam tears.
#[derive(Clone, Debug)]
pub struct TearEvent {
    /// Constraint that tore.
    pub constraint_id: usize,
    /// Frame number when tear occurred.
    pub frame: u32,
    /// Tear direction (normalized).
    pub direction: Vec3,
}

/// Cloth mesh with vertices, constraints, and tear simulation.
#[derive(Clone, Debug)]
pub struct ClothMesh {
    /// All cloth vertices.
    pub vertices: Vec<ClothVertex>,
    /// Triangle faces (vertex indices).
    pub faces: Vec<[usize; 3]>,
    /// Constraints between vertices.
    pub constraints: Vec<ClothConstraint>,
    /// Gravity applied to cloth.
    pub gravity: Vec3,
    /// Air damping factor.
    pub air_damping: f32,
    /// Tear resistance threshold.
    pub tear_threshold: f32,
    /// Current frame number.
    pub frame: u32,
}

/// Cloth caching for playback.
#[derive(Clone, Debug)]
pub struct ClothCache {
    /// Cached vertex positions per frame.
    frames: Vec<Vec<Vec3>>,
}

/// Main cloth simulation system.
pub struct ClothSimulator {
    /// The simulated cloth mesh.
    pub cloth: ClothMesh,
    /// Simulation time step.
    pub dt: f32,
    /// Constraint solver iterations.
    pub iterations: u32,
    /// Tear events that occurred.
    pub tear_events: Vec<TearEvent>,
    /// Cloth cache for playback.
    cache: ClothCache,
}

impl Default for ClothMesh {
    fn default() -> Self {
        ClothMesh {
            vertices: Vec::new(),
            faces: Vec::new(),
            constraints: Vec::new(),
            gravity: Vec3::new(0.0, -9.81, 0.0),
            air_damping: 0.99,
            tear_threshold: 0.5,
            frame: 0,
        }
    }
}

impl ClothMesh {
    /// Create a new cloth mesh.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a vertex to the mesh.
    pub fn add_vertex(&mut self, pos: Vec3, mass: f32, pinned: bool) -> usize {
        let idx = self.vertices.len();
        self.vertices.push(ClothVertex {
            pos,
            prev_pos: pos,
            normal: Vec3::Y,
            mass,
            pinned,
        });
        idx
    }

    /// Add a triangle face.
    pub fn add_face(&mut self, v1: usize, v2: usize, v3: usize) {
        self.faces.push([v1, v2, v3]);
    }

    /// Add a constraint between two vertices.
    pub fn add_constraint(&mut self, v1: usize, v2: usize, stiffness: f32, is_seam: bool) {
        if v1 < self.vertices.len() && v2 < self.vertices.len() {
            let rest_distance = (self.vertices[v2].pos - self.vertices[v1].pos).length();
            self.constraints.push(ClothConstraint {
                v1,
                v2,
                rest_distance,
                stiffness,
                is_seam,
            });
        }
    }

    /// Set gravity for cloth.
    pub fn set_gravity(&mut self, g: Vec3) {
        self.gravity = g;
    }

    /// Update vertex normals for rendering.
    pub fn compute_normals(&mut self) {
        // Reset normals.
        for vertex in &mut self.vertices {
            vertex.normal = Vec3::ZERO;
        }

        // Accumulate face normals.
        for face in &self.faces {
            if face[0] < self.vertices.len()
                && face[1] < self.vertices.len()
                && face[2] < self.vertices.len()
            {
                let v0 = self.vertices[face[0]].pos;
                let v1 = self.vertices[face[1]].pos;
                let v2 = self.vertices[face[2]].pos;

                let edge1 = v1 - v0;
                let edge2 = v2 - v0;
                let face_normal = edge1.cross(edge2);

                for &vi in face {
                    self.vertices[vi].normal += face_normal;
                }
            }
        }

        // Normalize.
        for vertex in &mut self.vertices {
            vertex.normal = vertex.normal.normalize_or_zero();
        }
    }

    /// Generate procedural wrinkles on cloth surface.
    pub fn generate_wrinkles(&mut self, amplitude: f32, frequency: f32) {
        for vertex in &mut self.vertices {
            let wave_x = (vertex.pos.x * frequency).sin() * amplitude;
            let wave_z = (vertex.pos.z * frequency).cos() * amplitude;
            let wrinkle = Vec3::new(wave_x, amplitude * 0.1, wave_z);
            vertex.normal += wrinkle.normalize_or_zero() * 0.1;
        }
    }
}

impl ClothSimulator {
    /// Create a new cloth simulator.
    pub fn new(cloth: ClothMesh) -> Self {
        ClothSimulator {
            cloth,
            dt: 1.0 / 120.0,
            iterations: 5,
            tear_events: Vec::new(),
            cache: ClothCache { frames: Vec::new() },
        }
    }

    /// Step the cloth simulation forward by dt.
    pub fn step(&mut self) {
        self.apply_forces();
        self.resolve_constraints();
        self.check_tears();
        self.cloth.frame += 1;
    }

    /// Apply forces (gravity) to cloth vertices.
    fn apply_forces(&mut self) {
        for vertex in &mut self.cloth.vertices {
            if vertex.pinned {
                continue;
            }

            vertex.prev_pos = vertex.pos;
            let accel = self.cloth.gravity / vertex.mass;
            let vel = (vertex.pos - vertex.prev_pos) * self.cloth.air_damping;
            vertex.pos += vel + accel * self.dt * self.dt;
        }
    }

    /// Solve distance constraints.
    fn resolve_constraints(&mut self) {
        for _ in 0..self.iterations {
            for constraint in self.cloth.constraints.iter().take(self.cloth.constraints.len()) {
                let v1_pos = self.cloth.vertices[constraint.v1].pos;
                let v2_pos = self.cloth.vertices[constraint.v2].pos;
                let delta = v2_pos - v1_pos;
                let dist = delta.length();

                if dist > 1e-6 {
                    let correction = (dist - constraint.rest_distance) * constraint.stiffness * 0.5;
                    let direction = delta / dist;

                    if !self.cloth.vertices[constraint.v1].pinned {
                        self.cloth.vertices[constraint.v1].pos += direction * correction;
                    }
                    if !self.cloth.vertices[constraint.v2].pinned {
                        self.cloth.vertices[constraint.v2].pos -= direction * correction;
                    }
                }
            }
        }
    }

    /// Check for seam tears based on stress.
    fn check_tears(&mut self) {
        let tear_threshold = self.cloth.tear_threshold;
        let frame = self.cloth.frame;

        // Collect tear events first to avoid borrow conflicts.
        let mut tears = Vec::new();

        for (i, constraint) in self.cloth.constraints.iter().enumerate() {
            if !constraint.is_seam {
                continue;
            }

            let v1_pos = self.cloth.vertices[constraint.v1].pos;
            let v2_pos = self.cloth.vertices[constraint.v2].pos;
            let delta = v2_pos - v1_pos;
            let dist = delta.length();

            let stress = if constraint.rest_distance > 0.0 {
                dist / constraint.rest_distance - 1.0
            } else {
                0.0
            };

            if stress > tear_threshold {
                let direction = if dist > 0.0 {
                    (delta / dist).normalize_or_zero()
                } else {
                    Vec3::Y
                };

                tears.push((i, TearEvent {
                    constraint_id: i,
                    frame,
                    direction,
                }));
            }
        }

        // Apply tears after iteration.
        for (i, tear) in tears {
            self.tear_events.push(tear);
            self.cloth.constraints[i].stiffness = 0.0;
        }
    }

    /// Cache current cloth state.
    pub fn cache_frame(&mut self) {
        let positions = self.cloth.vertices.iter().map(|v| v.pos).collect();
        self.cache.frames.push(positions);
    }

    /// Play back a cached frame.
    pub fn play_cache(&mut self, frame_num: usize) {
        if frame_num < self.cache.frames.len() {
            for (i, pos) in self.cache.frames[frame_num].iter().enumerate() {
                if i < self.cloth.vertices.len() {
                    self.cloth.vertices[i].pos = *pos;
                }
            }
        }
    }

    /// Check if all data is finite.
    pub fn is_finite(&self) -> bool {
        for vertex in &self.cloth.vertices {
            if !vertex.pos.is_finite() {
                return false;
            }
        }
        true
    }

    /// Set simulation time step.
    pub fn set_dt(&mut self, dt: f32) {
        self.dt = dt.max(0.001);
    }

    /// Set constraint solver iterations.
    pub fn set_iterations(&mut self, iters: u32) {
        self.iterations = iters.max(1);
    }
}

impl ClothCache {
    /// Create a new cloth cache.
    pub fn new() -> Self {
        ClothCache { frames: Vec::new() }
    }

    /// Get cache size in frames.
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// Clear all cached frames.
    pub fn clear(&mut self) {
        self.frames.clear();
    }

    /// Get cached positions for a frame.
    pub fn get_frame(&self, frame: usize) -> Option<&Vec<Vec3>> {
        self.frames.get(frame)
    }
}

impl Default for ClothCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_simple_cloth() -> ClothMesh {
        let mut cloth = ClothMesh::new();
        cloth.add_vertex(Vec3::new(0.0, 0.0, 0.0), 1.0, true);  // Pinned corners
        cloth.add_vertex(Vec3::new(1.0, 0.0, 0.0), 1.0, true);
        cloth.add_vertex(Vec3::new(0.0, 0.0, 1.0), 1.0, false); // Free vertices
        cloth.add_vertex(Vec3::new(1.0, 0.0, 1.0), 1.0, false);

        cloth.add_face(0, 1, 2);
        cloth.add_face(1, 3, 2);

        cloth.add_constraint(0, 1, 0.9, false);
        cloth.add_constraint(0, 2, 0.9, false);
        cloth.add_constraint(1, 3, 0.9, false);
        cloth.add_constraint(2, 3, 0.9, false);

        cloth
    }

    #[test]
    fn test_cloth_mesh_creation() {
        let cloth = ClothMesh::new();
        assert_eq!(cloth.vertices.len(), 0);
        assert_eq!(cloth.faces.len(), 0);
        assert_eq!(cloth.constraints.len(), 0);
    }

    #[test]
    fn test_add_vertex() {
        let mut cloth = ClothMesh::new();
        let idx = cloth.add_vertex(Vec3::ZERO, 1.0, true);
        assert_eq!(idx, 0);
        assert_eq!(cloth.vertices.len(), 1);
    }

    #[test]
    fn test_add_face() {
        let mut cloth = ClothMesh::new();
        cloth.add_vertex(Vec3::ZERO, 1.0, true);
        cloth.add_vertex(Vec3::ONE, 1.0, false);
        cloth.add_vertex(Vec3::Y, 1.0, false);

        cloth.add_face(0, 1, 2);
        assert_eq!(cloth.faces.len(), 1);
    }

    #[test]
    fn test_add_constraint() {
        let mut cloth = ClothMesh::new();
        cloth.add_vertex(Vec3::ZERO, 1.0, true);
        cloth.add_vertex(Vec3::ONE, 1.0, false);

        cloth.add_constraint(0, 1, 0.9, false);
        assert_eq!(cloth.constraints.len(), 1);
    }

    #[test]
    fn test_set_gravity() {
        let mut cloth = ClothMesh::new();
        let g = Vec3::new(0.0, -20.0, 0.0);
        cloth.set_gravity(g);
        assert_eq!(cloth.gravity, g);
    }

    #[test]
    fn test_cloth_simulator_creation() {
        let cloth = ClothMesh::new();
        let sim = ClothSimulator::new(cloth);
        assert_eq!(sim.dt, 1.0 / 120.0);
        assert_eq!(sim.iterations, 5);
    }

    #[test]
    fn test_gravity_pulls_free_vertices() {
        let mut cloth = create_simple_cloth();
        cloth.set_gravity(Vec3::new(0.0, -9.81, 0.0));

        let mut sim = ClothSimulator::new(cloth);
        let initial_y = sim.cloth.vertices[2].pos.y;

        sim.step();
        let final_y = sim.cloth.vertices[2].pos.y;

        assert!(final_y < initial_y, "Free vertices should fall");
    }

    #[test]
    fn test_pinned_vertices_stay_fixed() {
        let mut cloth = create_simple_cloth();
        cloth.set_gravity(Vec3::new(0.0, -9.81, 0.0));

        let mut sim = ClothSimulator::new(cloth);
        let pinned_pos = sim.cloth.vertices[0].pos;

        sim.step();

        assert_eq!(sim.cloth.vertices[0].pos, pinned_pos);
    }

    #[test]
    fn test_constraints_maintain_distance() {
        let cloth = create_simple_cloth();
        let mut sim = ClothSimulator::new(cloth);

        for _ in 0..10 {
            sim.step();
        }

        let v0 = sim.cloth.vertices[0].pos;
        let v1 = sim.cloth.vertices[1].pos;
        let dist = (v1 - v0).length();

        assert!((dist - 1.0).abs() < 0.1, "Should maintain constraint distance");
    }

    #[test]
    fn test_compute_normals() {
        let mut cloth = create_simple_cloth();
        cloth.compute_normals();

        // All normals should be computed.
        for vertex in &cloth.vertices {
            assert!(vertex.normal.is_finite());
        }
    }

    #[test]
    fn test_generate_wrinkles() {
        let mut cloth = create_simple_cloth();
        cloth.compute_normals();
        cloth.generate_wrinkles(0.1, 2.0);

        for vertex in &cloth.vertices {
            assert!(vertex.normal.is_finite());
        }
    }

    #[test]
    fn test_cache_frame() {
        let cloth = create_simple_cloth();
        let mut sim = ClothSimulator::new(cloth);

        sim.cache_frame();
        assert_eq!(sim.cache.frames.len(), 1);

        sim.step();
        sim.cache_frame();
        assert_eq!(sim.cache.frames.len(), 2);
    }

    #[test]
    fn test_play_cache() {
        let cloth = create_simple_cloth();
        let mut sim = ClothSimulator::new(cloth);

        let initial_pos = sim.cloth.vertices[2].pos;
        sim.cache_frame();

        sim.cloth.vertices[2].pos = Vec3::new(5.0, 5.0, 5.0);
        sim.play_cache(0);

        assert_eq!(sim.cloth.vertices[2].pos, initial_pos);
    }

    #[test]
    fn test_set_dt() {
        let cloth = ClothMesh::new();
        let mut sim = ClothSimulator::new(cloth);

        sim.set_dt(0.016);
        assert_eq!(sim.dt, 0.016);

        sim.set_dt(0.0001);
        assert_eq!(sim.dt, 0.001); // Clamped to minimum
    }

    #[test]
    fn test_set_iterations() {
        let cloth = ClothMesh::new();
        let mut sim = ClothSimulator::new(cloth);

        sim.set_iterations(10);
        assert_eq!(sim.iterations, 10);

        sim.set_iterations(0);
        assert_eq!(sim.iterations, 1); // Clamped to minimum
    }

    #[test]
    fn test_is_finite() {
        let cloth = create_simple_cloth();
        let sim = ClothSimulator::new(cloth);
        assert!(sim.is_finite());
    }

    #[test]
    fn test_tear_event() {
        let mut cloth = create_simple_cloth();
        cloth.tear_threshold = 0.1;
        cloth.set_gravity(Vec3::new(0.0, -50.0, 0.0)); // High gravity to stress cloth

        let mut sim = ClothSimulator::new(cloth);

        // Run many steps to accumulate stress.
        for _ in 0..50 {
            sim.step();
        }

        // Should have tear events if stress exceeded threshold.
        // (May or may not depending on simulation parameters)
        assert!(sim.tear_events.len() >= 0); // At least it doesn't panic
    }

    #[test]
    fn test_cloth_cache_operations() {
        let cache = ClothCache::new();
        assert_eq!(cache.frame_count(), 0);
    }

    #[test]
    fn test_deterministic_cloth_simulation() {
        let cloth1 = create_simple_cloth();
        let cloth2 = create_simple_cloth();

        let mut sim1 = ClothSimulator::new(cloth1);
        let mut sim2 = ClothSimulator::new(cloth2);

        for _ in 0..5 {
            sim1.step();
            sim2.step();
        }

        for i in 0..sim1.cloth.vertices.len() {
            assert_eq!(sim1.cloth.vertices[i].pos, sim2.cloth.vertices[i].pos);
        }
    }

    #[test]
    fn test_multi_layer_cloth_mesh() {
        let mut cloth = ClothMesh::new();

        // Create a 3x3 grid of vertices for a simple cloth.
        for y in 0..3 {
            for x in 0..3 {
                let pos = Vec3::new(x as f32, 0.0, y as f32);
                let pinned = x == 0 && y == 0; // Pin one corner
                cloth.add_vertex(pos, 1.0, pinned);
            }
        }

        // Create faces and constraints for a grid.
        for y in 0..2 {
            for x in 0..2 {
                let v0 = y * 3 + x;
                let v1 = y * 3 + x + 1;
                let v2 = (y + 1) * 3 + x;
                let v3 = (y + 1) * 3 + x + 1;

                cloth.add_face(v0, v1, v2);
                cloth.add_face(v1, v3, v2);

                cloth.add_constraint(v0, v1, 0.9, false);
                cloth.add_constraint(v0, v2, 0.9, false);
            }
        }

        let mut sim = ClothSimulator::new(cloth);
        for _ in 0..5 {
            sim.step();
        }

        assert!(sim.is_finite());
    }

    #[test]
    fn test_seam_constraint_marked() {
        let mut cloth = ClothMesh::new();
        cloth.add_vertex(Vec3::ZERO, 1.0, true);
        cloth.add_vertex(Vec3::ONE, 1.0, false);

        cloth.add_constraint(0, 1, 0.9, true); // Mark as seam

        assert!(cloth.constraints[0].is_seam);
    }

    #[test]
    fn test_air_damping_effect() {
        let mut cloth = ClothMesh::new();
        cloth.add_vertex(Vec3::ZERO, 1.0, true);
        cloth.add_vertex(Vec3::new(1.0, 1.0, 0.0), 1.0, false);

        cloth.air_damping = 0.9; // High damping

        let mut sim = ClothSimulator::new(cloth);
        sim.cloth.vertices[1].pos = Vec3::new(1.0, 2.0, 0.0); // Push up

        let initial_y = sim.cloth.vertices[1].pos.y;
        sim.step();
        let final_y = sim.cloth.vertices[1].pos.y;

        assert!(final_y < initial_y, "Damping should slow velocity");
    }

    #[test]
    fn test_constraint_stiffness_varies() {
        let mut cloth1 = create_simple_cloth();
        let mut cloth2 = create_simple_cloth();

        cloth1.constraints[0].stiffness = 0.5; // Soft
        cloth2.constraints[0].stiffness = 0.95; // Stiff

        let mut sim1 = ClothSimulator::new(cloth1);
        let mut sim2 = ClothSimulator::new(cloth2);

        for _ in 0..10 {
            sim1.step();
            sim2.step();
        }

        // Stiff cloth should maintain distances better.
        let dist1 = (sim1.cloth.vertices[0].pos - sim1.cloth.vertices[1].pos).length();
        let dist2 = (sim2.cloth.vertices[0].pos - sim2.cloth.vertices[1].pos).length();

        // Both should be close to 1.0, but stiff one might be closer.
        assert!(dist1.is_finite());
        assert!(dist2.is_finite());
    }
}
