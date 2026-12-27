//! Unit tests for Studio components
//!
//! This module contains comprehensive unit tests for core Studio functionality

use glam::{Vec2, Vec3, Vec4, Quat, Mat4};
use crate::fixtures::*;
use crate::assertions::*;

#[cfg(test)]
mod math_tests {
    use super::*;

    #[test]
    fn test_vec3_addition() {
        let v1 = Vec3::new(1.0, 2.0, 3.0);
        let v2 = Vec3::new(4.0, 5.0, 6.0);
        let result = v1 + v2;
        assert_vec3_approx(result, Vec3::new(5.0, 7.0, 9.0), 0.001);
    }

    #[test]
    fn test_vec3_subtraction() {
        let v1 = Vec3::new(5.0, 7.0, 9.0);
        let v2 = Vec3::new(1.0, 2.0, 3.0);
        let result = v1 - v2;
        assert_vec3_approx(result, Vec3::new(4.0, 5.0, 6.0), 0.001);
    }

    #[test]
    fn test_vec3_multiplication() {
        let v = Vec3::new(2.0, 3.0, 4.0);
        let result = v * 2.0;
        assert_vec3_approx(result, Vec3::new(4.0, 6.0, 8.0), 0.001);
    }

    #[test]
    fn test_vec3_dot_product() {
        let v1 = Vec3::new(1.0, 2.0, 3.0);
        let v2 = Vec3::new(4.0, 5.0, 6.0);
        let dot = v1.dot(v2);
        assert_float_approx(dot, 32.0, 0.001);
    }

    #[test]
    fn test_vec3_cross_product() {
        let v1 = Vec3::X;
        let v2 = Vec3::Y;
        let cross = v1.cross(v2);
        assert_vec3_approx(cross, Vec3::Z, 0.001);
    }

    #[test]
    fn test_vec3_length() {
        let v = Vec3::new(3.0, 4.0, 0.0);
        assert_float_approx(v.length(), 5.0, 0.001);
    }

    #[test]
    fn test_vec3_normalize() {
        let v = Vec3::new(3.0, 4.0, 0.0);
        let normalized = v.normalize();
        assert_float_approx(normalized.length(), 1.0, 0.001);
    }

    #[test]
    fn test_quat_identity() {
        let q = Quat::IDENTITY;
        assert_quat_approx(q, Quat::from_xyzw(0.0, 0.0, 0.0, 1.0), 0.001);
    }

    #[test]
    fn test_quat_multiplication() {
        let q1 = Quat::from_axis_angle(Vec3::Z, std::f32::consts::PI / 2.0);
        let q2 = Quat::from_axis_angle(Vec3::Z, std::f32::consts::PI / 2.0);
        let result = q1 * q2;
        let expected = Quat::from_axis_angle(Vec3::Z, std::f32::consts::PI);
        assert_quat_approx(result, expected, 0.01);
    }

    #[test]
    fn test_quat_conjugate() {
        let q = Quat::from_axis_angle(Vec3::Z, std::f32::consts::PI / 4.0);
        let conj = q.conjugate();
        let product = q * conj;
        assert_quat_approx(product, Quat::IDENTITY, 0.001);
    }

    #[test]
    fn test_mat4_identity() {
        let m = Mat4::IDENTITY;
        assert_mat4_approx(m, Mat4::IDENTITY, 0.001);
    }

    #[test]
    fn test_mat4_translation() {
        let v = Vec3::new(1.0, 2.0, 3.0);
        let m = Mat4::from_translation(v);
        let result = m * Vec4::new(1.0, 1.0, 1.0, 1.0);
        assert_vec4_approx(result, Vec4::new(2.0, 3.0, 4.0, 1.0), 0.001);
    }

    #[test]
    fn test_mat4_scale() {
        let scale = Vec3::new(2.0, 2.0, 2.0);
        let m = Mat4::from_scale(scale);
        let result = m * Vec4::new(1.0, 1.0, 1.0, 1.0);
        assert_vec4_approx(result, Vec4::new(2.0, 2.0, 2.0, 1.0), 0.001);
    }

    #[test]
    fn test_mat4_inverse() {
        let m = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0));
        let inv = m.inverse();
        let identity = m * inv;
        assert_mat4_approx(identity, Mat4::IDENTITY, 0.01);
    }

    #[test]
    fn test_vec2_distance() {
        let v1 = Vec2::new(0.0, 0.0);
        let v2 = Vec2::new(3.0, 4.0);
        let dist = v1.distance(v2);
        assert_float_approx(dist, 5.0, 0.001);
    }

    #[test]
    fn test_vec2_normalized() {
        let v = Vec2::new(3.0, 4.0);
        let normalized = v.normalize();
        assert_float_approx(normalized.length(), 1.0, 0.001);
    }
}

#[cfg(test)]
mod fixture_tests {
    use super::*;

    #[test]
    fn test_color_fixture_serialization() {
        let color = ColorFixture::red();
        let json = serde_json::to_string(&color).unwrap();
        let deserialized: ColorFixture = serde_json::from_str(&json).unwrap();
        assert_eq!(color, deserialized);
    }

    #[test]
    fn test_transform_fixture_composition() {
        let pos = Vec3::new(1.0, 2.0, 3.0);
        let scale = Vec3::new(2.0, 2.0, 2.0);
        let transform = TransformFixture::new(pos, Quat::IDENTITY, scale);
        assert_eq!(transform.position, pos);
        assert_eq!(transform.scale, scale);
    }

    #[test]
    fn test_physics_body_mass_positive() {
        let body = PhysicsBodyFixture::dynamic_body(5.0);
        assert!(body.mass > 0.0);
    }

    #[test]
    fn test_animation_state_frame_bounds() {
        let anim = AnimationStateFixture::new(50, 100, 1.0, true, false);
        assert!(anim.current_frame < anim.total_frames);
    }

    #[test]
    fn test_animation_state_speed_positive() {
        let anim = AnimationStateFixture::new(0, 60, 2.5, true, false);
        assert!(anim.playback_speed > 0.0);
    }

    #[test]
    fn test_color_fixture_copy_clone() {
        let color1 = ColorFixture::red();
        let color2 = color1;
        assert_eq!(color1, color2);
    }
}

#[cfg(test)]
mod assertion_tests {
    use super::*;

    #[test]
    fn test_float_comparison_exact() {
        let val = 1.5;
        assert_float_approx(val, 1.5, 0.001);
    }

    #[test]
    fn test_float_comparison_within_epsilon() {
        assert_float_approx(1.0, 1.0001, 0.001);
    }

    #[test]
    fn test_in_range_min() {
        assert_in_range(0, 0, 100);
    }

    #[test]
    fn test_in_range_max() {
        assert_in_range(100, 0, 100);
    }

    #[test]
    fn test_in_range_middle() {
        assert_in_range(50, 0, 100);
    }

    #[test]
    fn test_not_empty_vec() {
        assert_not_empty(&[1, 2, 3]);
    }

    #[test]
    fn test_same_length_equal() {
        assert_same_length(&[1, 2, 3], &[4, 5, 6]);
    }

    #[test]
    fn test_vec2_comparison() {
        assert_vec2_approx(Vec2::new(1.0, 2.0), Vec2::new(1.0, 2.0), 0.001);
    }

    #[test]
    fn test_vec3_comparison() {
        assert_vec3_approx(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 2.0, 3.0), 0.001);
    }

    #[test]
    fn test_vec4_comparison() {
        assert_vec4_approx(Vec4::new(1.0, 2.0, 3.0, 4.0), Vec4::new(1.0, 2.0, 3.0, 4.0), 0.001);
    }

    #[test]
    fn test_quat_comparison() {
        assert_quat_approx(Quat::IDENTITY, Quat::IDENTITY, 0.001);
    }

    #[test]
    fn test_mat4_comparison() {
        assert_mat4_approx(Mat4::IDENTITY, Mat4::IDENTITY, 0.001);
    }
}

#[cfg(test)]
mod geometry_tests {
    use super::*;

    #[test]
    fn test_vec3_zero() {
        assert_vec3_approx(Vec3::ZERO, Vec3::new(0.0, 0.0, 0.0), 0.001);
    }

    #[test]
    fn test_vec3_one() {
        assert_vec3_approx(Vec3::ONE, Vec3::new(1.0, 1.0, 1.0), 0.001);
    }

    #[test]
    fn test_vec3_x_axis() {
        assert_vec3_approx(Vec3::X, Vec3::new(1.0, 0.0, 0.0), 0.001);
    }

    #[test]
    fn test_vec3_y_axis() {
        assert_vec3_approx(Vec3::Y, Vec3::new(0.0, 1.0, 0.0), 0.001);
    }

    #[test]
    fn test_vec3_z_axis() {
        assert_vec3_approx(Vec3::Z, Vec3::new(0.0, 0.0, 1.0), 0.001);
    }

    #[test]
    fn test_vec3_negation() {
        let v = Vec3::new(1.0, 2.0, 3.0);
        let neg = -v;
        assert_vec3_approx(neg, Vec3::new(-1.0, -2.0, -3.0), 0.001);
    }

    #[test]
    fn test_quat_axis_angle() {
        let angle = std::f32::consts::FRAC_PI_2;
        let q = Quat::from_axis_angle(Vec3::Z, angle);
        assert!(q.is_normalized());
    }

    #[test]
    fn test_mat4_determinant_identity() {
        let det = Mat4::IDENTITY.determinant();
        assert_float_approx(det, 1.0, 0.001);
    }

    #[test]
    fn test_vec3_lerp() {
        let v1 = Vec3::ZERO;
        let v2 = Vec3::ONE;
        let lerp = v1.lerp(v2, 0.5);
        assert_vec3_approx(lerp, Vec3::new(0.5, 0.5, 0.5), 0.001);
    }

    #[test]
    fn test_quat_lerp() {
        let q1 = Quat::IDENTITY;
        let q2 = Quat::from_axis_angle(Vec3::Z, std::f32::consts::FRAC_PI_4);
        let lerp = q1.lerp(q2, 0.5);
        assert!(lerp.is_normalized());
    }
}

#[cfg(test)]
mod utility_tests {
    use super::*;

    #[test]
    fn test_clamp_min() {
        let val = -5i32;
        let clamped = val.max(-10).min(10);
        assert_in_range(clamped, -10, 10);
    }

    #[test]
    fn test_clamp_max() {
        let val = 15i32;
        let clamped = val.max(-10).min(10);
        assert_in_range(clamped, -10, 10);
    }

    #[test]
    fn test_clamp_within_range() {
        let val = 5i32;
        let clamped = val.max(-10).min(10);
        assert_in_range(clamped, -10, 10);
    }

    #[test]
    fn test_vec_iteration() {
        let v = Vec3::new(1.0, 2.0, 3.0);
        let components = [v.x, v.y, v.z];
        assert_eq!(components.len(), 3);
    }

    #[test]
    fn test_vec_access() {
        let v = Vec3::new(10.0, 20.0, 30.0);
        assert_float_approx(v.x, 10.0, 0.001);
        assert_float_approx(v.y, 20.0, 0.001);
        assert_float_approx(v.z, 30.0, 0.001);
    }

    #[test]
    fn test_vec4_access() {
        let v = Vec4::new(1.0, 2.0, 3.0, 4.0);
        assert_float_approx(v.x, 1.0, 0.001);
        assert_float_approx(v.y, 2.0, 0.001);
        assert_float_approx(v.z, 3.0, 0.001);
        assert_float_approx(v.w, 4.0, 0.001);
    }

    #[test]
    fn test_quat_access() {
        let q = Quat::from_xyzw(0.0, 0.0, 0.0, 1.0);
        assert_float_approx(q.w, 1.0, 0.001);
    }

    #[test]
    fn test_array_processing() {
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        assert_not_empty(&values);
    }
}
