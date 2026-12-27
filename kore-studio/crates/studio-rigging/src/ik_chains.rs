use glam::{Vec3, Quat};

/// Advanced pole vector solver for multi-chain IK
#[derive(Clone, Debug)]
pub struct PoleVectorConstraint {
    pole_position: Vec3,
    bone_indices: Vec<usize>,
    weight: f32,
}

impl PoleVectorConstraint {
    pub fn new(pole_position: Vec3, bone_indices: Vec<usize>) -> Self {
        Self {
            pole_position,
            bone_indices,
            weight: 1.0,
        }
    }

    pub fn set_weight(&mut self, weight: f32) {
        self.weight = weight.max(0.0).min(1.0);
    }

    pub fn compute_plane_normal(&self, start_pos: Vec3, end_pos: Vec3) -> Vec3 {
        let chain_vec = (end_pos - start_pos).normalize();
        let pole_vec = (self.pole_position - start_pos).normalize();
        chain_vec.cross(pole_vec).normalize()
    }

    pub fn project_to_plane(&self, point: Vec3, plane_normal: Vec3, start_pos: Vec3) -> Vec3 {
        let to_point = point - start_pos;
        let projected = to_point - plane_normal * to_point.dot(plane_normal);
        start_pos + projected
    }
}

/// Transform for a bone in IK chain
#[derive(Clone, Debug, PartialEq)]
pub struct BoneTransform {
    pub position: Vec3,
    pub rotation: Quat,
}

impl BoneTransform {
    pub fn new(position: Vec3, rotation: Quat) -> Self {
        Self { position, rotation }
    }

    pub fn identity() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
        }
    }

    pub fn distance_to(&self, other: &BoneTransform) -> f32 {
        (self.position - other.position).length()
    }
}

impl Default for BoneTransform {
    fn default() -> Self {
        Self::identity()
    }
}

/// Inverse Kinematics chain solver with advanced multi-chain support
pub struct IKChain {
    bones: Vec<BoneTransform>,
    lengths: Vec<f32>,
    target: Vec3,
    iterations: usize,
    tolerance: f32,
    pole_vector: Option<PoleVectorConstraint>,
    pinned_bones: Vec<bool>,
}

impl IKChain {
    pub fn new(bone_positions: Vec<Vec3>) -> Self {
        let mut lengths = Vec::new();
        for i in 1..bone_positions.len() {
            let length = (bone_positions[i] - bone_positions[i-1]).length();
            lengths.push(length);
        }

        let bone_count = bone_positions.len();
        let bones = bone_positions.into_iter()
            .map(|pos| BoneTransform::new(pos, Quat::IDENTITY))
            .collect();

        Self {
            bones,
            lengths,
            target: Vec3::ZERO,
            iterations: 10,
            tolerance: 0.001,
            pole_vector: None,
            pinned_bones: vec![false; bone_count],
        }
    }

    pub fn set_target(&mut self, target: Vec3) {
        self.target = target;
    }

    pub fn set_iterations(&mut self, iterations: usize) {
        self.iterations = iterations;
    }

    pub fn set_tolerance(&mut self, tolerance: f32) {
        self.tolerance = tolerance;
    }

    pub fn set_pole_vector(&mut self, pole_pos: Vec3) {
        let indices: Vec<usize> = (0..self.bones.len()).collect();
        self.pole_vector = Some(PoleVectorConstraint::new(pole_pos, indices));
    }

    pub fn set_pole_vector_weight(&mut self, weight: f32) {
        if let Some(pv) = &mut self.pole_vector {
            pv.set_weight(weight);
        }
    }

    pub fn pin_bone(&mut self, bone_index: usize) {
        if bone_index < self.pinned_bones.len() {
            self.pinned_bones[bone_index] = true;
        }
    }

    pub fn unpin_bone(&mut self, bone_index: usize) {
        if bone_index < self.pinned_bones.len() {
            self.pinned_bones[bone_index] = false;
        }
    }

    pub fn is_bone_pinned(&self, bone_index: usize) -> bool {
        self.pinned_bones.get(bone_index).copied().unwrap_or(false)
    }

    pub fn bone_count(&self) -> usize {
        self.bones.len()
    }

    pub fn get_bone(&self, index: usize) -> Option<&BoneTransform> {
        self.bones.get(index)
    }

    pub fn get_bone_mut(&mut self, index: usize) -> Option<&mut BoneTransform> {
        self.bones.get_mut(index)
    }

    pub fn solve(&mut self) -> bool {
        let max_reach = self.lengths.iter().sum::<f32>();
        let distance_to_target = (self.bones[0].position - self.target).length();

        if distance_to_target > max_reach {
            let direction = (self.target - self.bones[0].position).normalize();
            let mut position = self.bones[0].position;
            for i in 1..self.bones.len() {
                position += direction * self.lengths[i-1];
                self.bones[i].position = position;
            }
            return false;
        }

        for _ in 0..self.iterations {
            self.bones[self.bones.len()-1].position = self.target;

            // Backward pass - enforce bone lengths from end to root
            for i in (1..self.bones.len()).rev() {
                if self.pinned_bones.get(i).copied().unwrap_or(false) {
                    continue;
                }
                let direction = (self.bones[i-1].position - self.bones[i].position).normalize();
                self.bones[i].position = self.bones[i-1].position + direction * self.lengths[i-1];
            }

            // Forward pass - enforce bone lengths from root to end
            for i in 1..self.bones.len() {
                if self.pinned_bones.get(i).copied().unwrap_or(false) {
                    continue;
                }
                let direction = (self.bones[i].position - self.bones[i-1].position).normalize();
                self.bones[i].position = self.bones[i-1].position + direction * self.lengths[i-1];
            }

            // Apply pole vector constraint if present
            if let Some(pv) = &self.pole_vector {
                if pv.weight > 0.001 {
                    let root_pos = self.bones[0].position;
                    let end_pos = self.bones[self.bones.len()-1].position;
                    let plane_normal = pv.compute_plane_normal(root_pos, end_pos);

                    for i in 1..self.bones.len()-1 {
                        let proj = pv.project_to_plane(self.bones[i].position, plane_normal, root_pos);
                        let blend = proj * pv.weight + self.bones[i].position * (1.0 - pv.weight);
                        self.bones[i].position = blend;
                    }
                }
            }

            let end_effector = self.bones.last().unwrap();
            if (end_effector.position - self.target).length() < self.tolerance {
                return true;
            }
        }

        false
    }

    pub fn get_end_effector_position(&self) -> Vec3 {
        self.bones.last().map(|b| b.position).unwrap_or(Vec3::ZERO)
    }

    pub fn calculate_rotations(&mut self) {
        for i in 0..self.bones.len()-1 {
            let current_pos = self.bones[i].position;
            let next_pos = self.bones[i+1].position;
            let direction = (next_pos - current_pos).normalize();

            let up = if direction.cross(Vec3::Y).length() > 0.001 {
                Vec3::Y
            } else {
                Vec3::X
            };

            let forward = direction;
            let right = up.cross(forward).normalize();
            let new_up = forward.cross(right).normalize();

            self.bones[i].rotation = Quat::from_rotation_arc(Vec3::Z, forward);
        }
    }

    pub fn chain_length(&self) -> f32 {
        self.lengths.iter().sum()
    }
}

pub struct IKSolver {
    chains: Vec<IKChain>,
}

impl IKSolver {
    pub fn new() -> Self {
        Self {
            chains: Vec::new(),
        }
    }

    pub fn add_chain(&mut self, chain: IKChain) -> usize {
        let idx = self.chains.len();
        self.chains.push(chain);
        idx
    }

    pub fn get_chain(&self, index: usize) -> Option<&IKChain> {
        self.chains.get(index)
    }

    pub fn get_chain_mut(&mut self, index: usize) -> Option<&mut IKChain> {
        self.chains.get_mut(index)
    }

    pub fn solve_all(&mut self) -> usize {
        let mut solved_count = 0;
        for chain in &mut self.chains {
            if chain.solve() {
                solved_count += 1;
                chain.calculate_rotations();
            }
        }
        solved_count
    }

    pub fn chain_count(&self) -> usize {
        self.chains.len()
    }
}

impl Default for IKSolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bone_transform_creation() {
        let bt = BoneTransform::new(Vec3::new(1.0, 2.0, 3.0), Quat::IDENTITY);
        assert_eq!(bt.position, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(bt.rotation, Quat::IDENTITY);
    }

    #[test]
    fn test_bone_transform_identity() {
        let bt = BoneTransform::identity();
        assert_eq!(bt.position, Vec3::ZERO);
        assert_eq!(bt.rotation, Quat::IDENTITY);
    }

    #[test]
    fn test_bone_transform_default() {
        let bt = BoneTransform::default();
        assert_eq!(bt, BoneTransform::identity());
    }

    #[test]
    fn test_bone_transform_distance() {
        let bt1 = BoneTransform::new(Vec3::ZERO, Quat::IDENTITY);
        let bt2 = BoneTransform::new(Vec3::new(3.0, 4.0, 0.0), Quat::IDENTITY);
        assert!((bt1.distance_to(&bt2) - 5.0).abs() < 0.0001);
    }

    #[test]
    fn test_ik_chain_creation() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let chain = IKChain::new(positions);
        assert_eq!(chain.bone_count(), 2);
        assert_eq!(chain.lengths.len(), 1);
    }

    #[test]
    fn test_ik_chain_set_target() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.set_target(Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(chain.target, Vec3::new(2.0, 0.0, 0.0));
    }

    #[test]
    fn test_ik_chain_set_iterations() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.set_iterations(20);
        assert_eq!(chain.iterations, 20);
    }

    #[test]
    fn test_ik_chain_set_tolerance() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.set_tolerance(0.01);
        assert_eq!(chain.tolerance, 0.01);
    }

    #[test]
    fn test_ik_chain_bone_count() {
        let positions = vec![
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
        ];
        let chain = IKChain::new(positions);
        assert_eq!(chain.bone_count(), 3);
    }

    #[test]
    fn test_ik_chain_get_bone() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let chain = IKChain::new(positions);
        let bone = chain.get_bone(0).unwrap();
        assert_eq!(bone.position, Vec3::ZERO);
    }

    #[test]
    fn test_ik_chain_chain_length() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0)];
        let chain = IKChain::new(positions);
        assert!((chain.chain_length() - 2.0).abs() < 0.0001);
    }

    #[test]
    fn test_ik_chain_get_end_effector_position() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let chain = IKChain::new(positions);
        assert_eq!(chain.get_end_effector_position(), Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn test_ik_chain_solve_reachable() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.set_target(Vec3::new(1.5, 0.0, 0.0));
        let _ = chain.solve();

        let end_pos = chain.get_end_effector_position();
        assert!((end_pos - chain.target).length() < 0.01);
    }

    #[test]
    fn test_ik_chain_solve_unreachable() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.set_target(Vec3::new(10.0, 0.0, 0.0));
        let solved = chain.solve();

        assert!(!solved);
        let end_pos = chain.get_end_effector_position();
        let direction = (chain.target - Vec3::ZERO).normalize();
        let expected = direction;
        assert!((end_pos.normalize() - expected).length() < 0.1);
    }

    #[test]
    fn test_ik_chain_calculate_rotations() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.calculate_rotations();

        let bone = chain.get_bone(0).unwrap();
        assert!(bone.rotation != Quat::IDENTITY);
    }

    #[test]
    fn test_ik_solver_creation() {
        let solver = IKSolver::new();
        assert_eq!(solver.chain_count(), 0);
    }

    #[test]
    fn test_ik_solver_add_chain() {
        let mut solver = IKSolver::new();
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let chain = IKChain::new(positions);

        let idx = solver.add_chain(chain);
        assert_eq!(idx, 0);
        assert_eq!(solver.chain_count(), 1);
    }

    #[test]
    fn test_ik_solver_get_chain() {
        let mut solver = IKSolver::new();
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let chain = IKChain::new(positions);

        solver.add_chain(chain);
        let retrieved = solver.get_chain(0).unwrap();
        assert_eq!(retrieved.bone_count(), 2);
    }

    #[test]
    fn test_ik_solver_solve_all() {
        let mut solver = IKSolver::new();

        let mut chain1 = IKChain::new(vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)]);
        chain1.set_target(Vec3::new(0.5, 0.0, 0.0));

        solver.add_chain(chain1);
        let solved = solver.solve_all();
        assert_eq!(solved, 1);
    }

    #[test]
    fn test_ik_solver_default() {
        let solver = IKSolver::default();
        assert_eq!(solver.chain_count(), 0);
    }

    #[test]
    fn test_ik_chain_multiple_bones() {
        let mut positions = vec![Vec3::ZERO];
        for i in 1..5 {
            positions.push(Vec3::new(i as f32, 0.0, 0.0));
        }
        let chain = IKChain::new(positions);
        assert_eq!(chain.bone_count(), 5);
    }

    #[test]
    fn test_ik_chain_get_bone_mut() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        let bone = chain.get_bone_mut(0).unwrap();
        bone.position = Vec3::new(5.0, 5.0, 5.0);

        assert_eq!(chain.get_bone(0).unwrap().position, Vec3::new(5.0, 5.0, 5.0));
    }

    #[test]
    fn test_pole_vector_constraint_creation() {
        let pvc = PoleVectorConstraint::new(Vec3::new(0.0, 1.0, 0.0), vec![0, 1, 2]);
        assert_eq!(pvc.pole_position, Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(pvc.bone_indices.len(), 3);
        assert_eq!(pvc.weight, 1.0);
    }

    #[test]
    fn test_pole_vector_constraint_set_weight() {
        let mut pvc = PoleVectorConstraint::new(Vec3::new(0.0, 1.0, 0.0), vec![0, 1]);
        pvc.set_weight(0.5);
        assert_eq!(pvc.weight, 0.5);
    }

    #[test]
    fn test_pole_vector_constraint_weight_clamped() {
        let mut pvc = PoleVectorConstraint::new(Vec3::new(0.0, 1.0, 0.0), vec![0]);
        pvc.set_weight(1.5);
        assert_eq!(pvc.weight, 1.0);
        pvc.set_weight(-0.5);
        assert_eq!(pvc.weight, 0.0);
    }

    #[test]
    fn test_pole_vector_compute_plane_normal() {
        let pvc = PoleVectorConstraint::new(Vec3::new(0.0, 1.0, 0.0), vec![]);
        let normal = pvc.compute_plane_normal(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0));
        assert!((normal - Vec3::Z).length() < 0.001 || (normal + Vec3::Z).length() < 0.001);
    }

    #[test]
    fn test_pole_vector_project_to_plane() {
        let pvc = PoleVectorConstraint::new(Vec3::new(0.0, 1.0, 0.0), vec![]);
        let plane_normal = Vec3::Y;
        let start = Vec3::ZERO;
        let point = Vec3::new(1.0, 2.0, 3.0);

        let projected = pvc.project_to_plane(point, plane_normal, start);
        assert_eq!(projected.y, 0.0);
    }

    #[test]
    fn test_ik_chain_set_pole_vector() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.set_pole_vector(Vec3::new(0.0, 1.0, 0.0));

        assert!(chain.pole_vector.is_some());
    }

    #[test]
    fn test_ik_chain_set_pole_vector_weight() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.set_pole_vector(Vec3::new(0.0, 1.0, 0.0));
        chain.set_pole_vector_weight(0.7);

        if let Some(pv) = &chain.pole_vector {
            assert_eq!(pv.weight, 0.7);
        }
    }

    #[test]
    fn test_ik_chain_pin_bone() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.pin_bone(1);

        assert!(chain.is_bone_pinned(1));
        assert!(!chain.is_bone_pinned(0));
    }

    #[test]
    fn test_ik_chain_unpin_bone() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.pin_bone(0);
        assert!(chain.is_bone_pinned(0));

        chain.unpin_bone(0);
        assert!(!chain.is_bone_pinned(0));
    }

    #[test]
    fn test_ik_chain_solve_with_pinned_bones() {
        let positions = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0)];
        let mut chain = IKChain::new(positions);
        chain.pin_bone(0);
        chain.set_target(Vec3::new(1.5, 0.0, 0.0));

        let _ = chain.solve();
        assert_eq!(chain.get_bone(0).unwrap().position, Vec3::ZERO);
    }

    #[test]
    fn test_ik_solver_multi_chain_solve() {
        let mut solver = IKSolver::new();

        let mut chain1 = IKChain::new(vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)]);
        chain1.set_target(Vec3::new(0.5, 0.0, 0.0));

        let mut chain2 = IKChain::new(vec![Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0)]);
        chain2.set_target(Vec3::new(0.0, 0.5, 0.0));

        solver.add_chain(chain1);
        solver.add_chain(chain2);

        let solved = solver.solve_all();
        assert_eq!(solved, 2);
    }
}
