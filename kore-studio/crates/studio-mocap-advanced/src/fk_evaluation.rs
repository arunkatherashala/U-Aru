//! Forward Kinematics (FK) evaluation for skeletal animation.

use glam::{Vec3, Quat, Mat4};

/// Local transform for a bone.
#[derive(Clone, Debug)]
pub struct LocalTransform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl LocalTransform {
    pub fn new(position: Vec3, rotation: Quat, scale: Vec3) -> Self {
        Self { position, rotation, scale }
    }

    pub fn identity() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    pub fn to_matrix(&self) -> Mat4 {
        Mat4::from_translation(self.position)
            * Mat4::from_quat(self.rotation)
            * Mat4::from_scale(self.scale)
    }

    pub fn compose(&self, other: &LocalTransform) -> LocalTransform {
        let mat = self.to_matrix() * other.to_matrix();
        LocalTransform::from_matrix(&mat)
    }

    pub fn from_matrix(m: &Mat4) -> Self {
        let scale = Vec3::new(
            m.x_axis.truncate().length(),
            m.y_axis.truncate().length(),
            m.z_axis.truncate().length(),
        );
        let position = m.translation();
        let rotation = Quat::from_mat4(m);
        Self { position, rotation, scale }
    }
}

/// FK evaluator for skeletal hierarchies.
#[derive(Clone, Debug)]
pub struct FKEvaluator {
    pub bones: Vec<Option<usize>>,
}

impl FKEvaluator {
    pub fn new(parent_indices: Vec<Option<usize>>) -> Self {
        Self { bones: parent_indices }
    }

    pub fn evaluate(&self, local_transforms: &[LocalTransform]) -> Vec<Mat4> {
        let mut world_transforms = Vec::with_capacity(local_transforms.len());

        for i in 0..local_transforms.len() {
            let local_mat = local_transforms[i].to_matrix();

            if let Some(parent_idx) = self.bones[i] {
                let parent_world = world_transforms[parent_idx];
                let world_mat = parent_world * local_mat;
                world_transforms.push(world_mat);
            } else {
                world_transforms.push(local_mat);
            }
        }

        world_transforms
    }

    pub fn get_position(&self, local_transforms: &[LocalTransform], bone_idx: usize) -> Vec3 {
        let world = self.evaluate(local_transforms);
        world[bone_idx].translation()
    }

    pub fn get_rotation(&self, local_transforms: &[LocalTransform], bone_idx: usize) -> Quat {
        let world = self.evaluate(local_transforms);
        Quat::from_mat4(&world[bone_idx])
    }

    pub fn from_chain(length: usize) -> Self {
        let parents = (0..length)
            .map(|i| if i == 0 { None } else { Some(i - 1) })
            .collect();
        Self::new(parents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_transform_creation() {
        let transform = LocalTransform::new(Vec3::ONE, Quat::IDENTITY, Vec3::ONE);
        assert_eq!(transform.position, Vec3::ONE);
    }

    #[test]
    fn local_transform_identity() {
        let identity = LocalTransform::identity();
        assert_eq!(identity.position, Vec3::ZERO);
    }

    #[test]
    fn local_transform_to_matrix() {
        let transform = LocalTransform::new(Vec3::new(1.0, 2.0, 3.0), Quat::IDENTITY, Vec3::ONE);
        let matrix = transform.to_matrix();
        assert_eq!(matrix.translation(), Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn fk_evaluator_single_bone() {
        let evaluator = FKEvaluator::new(vec![None]);
        let local = vec![LocalTransform::new(Vec3::new(1.0, 2.0, 3.0), Quat::IDENTITY, Vec3::ONE)];
        let world = evaluator.evaluate(&local);
        assert_eq!(world.len(), 1);
    }

    #[test]
    fn fk_evaluator_chain() {
        let evaluator = FKEvaluator::from_chain(3);
        let local = vec![
            LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
            LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
            LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
        ];
        let world = evaluator.evaluate(&local);
        assert_eq!(world.len(), 3);
    }

    #[test]
    fn fk_evaluator_with_rotation() {
        let evaluator = FKEvaluator::from_chain(2);
        let angle = std::f32::consts::FRAC_PI_2;
        let local = vec![
            LocalTransform::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::Z, angle), Vec3::ONE),
            LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
        ];
        let world = evaluator.evaluate(&local);
        let pos = world[1].translation();
        assert!((pos.x - 0.0).abs() < 1e-5);
    }

    #[test]
    fn fk_evaluator_get_position() {
        let evaluator = FKEvaluator::from_chain(3);
        let local = vec![
            LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
            LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
            LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
        ];
        let pos0 = evaluator.get_position(&local, 0);
        let pos1 = evaluator.get_position(&local, 1);
        let pos2 = evaluator.get_position(&local, 2);
        assert_eq!(pos0, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(pos1, Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(pos2, Vec3::new(3.0, 0.0, 0.0));
    }

    #[test]
    fn fk_evaluator_tree_structure() {
        let parents = vec![None, Some(0), Some(0)];
        let evaluator = FKEvaluator::new(parents);
        let local = vec![
            LocalTransform::new(Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, Vec3::ONE),
            LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
            LocalTransform::new(Vec3::new(-1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
        ];
        let world = evaluator.evaluate(&local);
        assert_eq!(world[1].translation(), Vec3::new(1.0, 1.0, 0.0));
    }

    #[test]
    fn fk_evaluator_deterministic() {
        let evaluator = FKEvaluator::from_chain(5);
        let local: Vec<_> = (0..5)
            .map(|i| LocalTransform::new(Vec3::new(i as f32, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE))
            .collect();
        let world1 = evaluator.evaluate(&local);
        let world2 = evaluator.evaluate(&local);
        for i in 0..world1.len() {
            assert_eq!(world1[i], world2[i]);
        }
    }

    #[test]
    fn fk_evaluator_long_chain() {
        let evaluator = FKEvaluator::from_chain(10);
        let local: Vec<_> = (0..10)
            .map(|_| LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE))
            .collect();
        let world = evaluator.evaluate(&local);
        assert_eq!(world.len(), 10);
    }

    #[test]
    fn fk_evaluator_empty_chain() {
        let evaluator = FKEvaluator::new(vec![]);
        let local = vec![];
        let world = evaluator.evaluate(&local);
        assert_eq!(world.len(), 0);
    }

    #[test]
    fn local_transform_matrix_roundtrip() {
        let original = LocalTransform::new(
            Vec3::new(1.0, 2.0, 3.0),
            Quat::from_axis_angle(Vec3::Z, 0.5),
            Vec3::new(1.0, 1.0, 1.0),
        );
        let matrix = original.to_matrix();
        let roundtrip = LocalTransform::from_matrix(&matrix);
        assert!((roundtrip.position - original.position).length() < 1e-5);
    }

    #[test]
    fn local_transform_compose() {
        let t1 = LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE);
        let t2 = LocalTransform::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE);
        let composed = t1.compose(&t2);
        assert!((composed.position - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-5);
    }
}
