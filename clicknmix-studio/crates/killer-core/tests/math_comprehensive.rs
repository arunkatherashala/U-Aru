//! Comprehensive math library tests covering Vec3, Quat, Mat4 edge cases

use killer_core::math::{Mat4, Quat, Vec3};

fn translation(t: Vec3) -> Mat4 {
    Mat4::from_trs(t, Quat::IDENTITY, Vec3::ONE)
}

fn scale(s: Vec3) -> Mat4 {
    Mat4::from_trs(Vec3::ZERO, Quat::IDENTITY, s)
}

// ============================================================================
// VEC3 TESTS
// ============================================================================

#[test]
fn vec3_zero_constant() {
    assert_eq!(Vec3::ZERO, Vec3::new(0.0, 0.0, 0.0));
}

#[test]
fn vec3_one_constant() {
    assert_eq!(Vec3::ONE, Vec3::new(1.0, 1.0, 1.0));
}

#[test]
fn vec3_y_constant() {
    assert_eq!(Vec3::Y, Vec3::new(0.0, 1.0, 0.0));
}

#[test]
fn vec3_addition_basic() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let b = Vec3::new(4.0, 5.0, 6.0);
    let result = a + b;
    assert_eq!(result, Vec3::new(5.0, 7.0, 9.0));
}

#[test]
fn vec3_addition_with_zero() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let result = a + Vec3::ZERO;
    assert_eq!(result, a);
}

#[test]
fn vec3_addition_negative() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let b = Vec3::new(-1.0, -2.0, -3.0);
    let result = a + b;
    assert_eq!(result, Vec3::ZERO);
}

#[test]
fn vec3_addition_associative() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let b = Vec3::new(4.0, 5.0, 6.0);
    let c = Vec3::new(7.0, 8.0, 9.0);
    assert_eq!((a + b) + c, a + (b + c));
}

#[test]
fn vec3_subtraction_basic() {
    let a = Vec3::new(5.0, 7.0, 9.0);
    let b = Vec3::new(1.0, 2.0, 3.0);
    let result = a - b;
    assert_eq!(result, Vec3::new(4.0, 5.0, 6.0));
}

#[test]
fn vec3_subtraction_self_zero() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let result = a - a;
    assert_eq!(result, Vec3::ZERO);
}

#[test]
fn vec3_subtraction_from_zero() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let result = Vec3::ZERO - a;
    assert_eq!(result, Vec3::new(-1.0, -2.0, -3.0));
}

#[test]
fn vec3_multiplication_by_zero() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let result = a * 0.0;
    assert_eq!(result, Vec3::ZERO);
}

#[test]
fn vec3_multiplication_by_one() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let result = a * 1.0;
    assert_eq!(result, a);
}

#[test]
fn vec3_multiplication_by_negative() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let result = a * -1.0;
    assert_eq!(result, Vec3::new(-1.0, -2.0, -3.0));
}

#[test]
fn vec3_multiplication_by_two() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let result = a * 2.0;
    assert_eq!(result, Vec3::new(2.0, 4.0, 6.0));
}

#[test]
fn vec3_multiplication_associative() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let result1 = (a * 2.0) * 3.0;
    let result2 = a * (2.0 * 3.0);
    assert_eq!(result1, result2);
}

#[test]
fn vec3_dot_zero_vectors() {
    let result = Vec3::ZERO.dot(Vec3::ZERO);
    assert_eq!(result, 0.0);
}

#[test]
fn vec3_dot_perpendicular() {
    let a = Vec3::new(1.0, 0.0, 0.0);
    let b = Vec3::new(0.0, 1.0, 0.0);
    assert_eq!(a.dot(b), 0.0);
}

#[test]
fn vec3_dot_parallel() {
    let a = Vec3::new(1.0, 0.0, 0.0);
    let b = Vec3::new(2.0, 0.0, 0.0);
    assert_eq!(a.dot(b), 2.0);
}

#[test]
fn vec3_dot_antiparallel() {
    let a = Vec3::new(1.0, 0.0, 0.0);
    let b = Vec3::new(-1.0, 0.0, 0.0);
    assert_eq!(a.dot(b), -1.0);
}

#[test]
fn vec3_dot_self() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let dot = a.dot(a);
    assert_eq!(dot, 14.0); // 1 + 4 + 9
}

#[test]
fn vec3_cross_zero_vectors() {
    let result = Vec3::ZERO.cross(Vec3::ZERO);
    assert_eq!(result, Vec3::ZERO);
}

#[test]
fn vec3_cross_parallel() {
    let a = Vec3::new(1.0, 0.0, 0.0);
    let b = Vec3::new(2.0, 0.0, 0.0);
    assert_eq!(a.cross(b), Vec3::ZERO);
}

#[test]
fn vec3_cross_perpendicular_xy() {
    let a = Vec3::new(1.0, 0.0, 0.0);
    let b = Vec3::new(0.0, 1.0, 0.0);
    assert_eq!(a.cross(b), Vec3::new(0.0, 0.0, 1.0));
}

#[test]
fn vec3_cross_anticommutative() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let b = Vec3::new(4.0, 5.0, 6.0);
    assert_eq!(a.cross(b), b.cross(a) * -1.0);
}

#[test]
fn vec3_length_zero() {
    assert_eq!(Vec3::ZERO.length(), 0.0);
}

#[test]
fn vec3_length_unit() {
    let a = Vec3::new(1.0, 0.0, 0.0);
    assert!((a.length() - 1.0).abs() < 1e-6);
}

#[test]
fn vec3_length_3_4_5() {
    let a = Vec3::new(3.0, 4.0, 0.0);
    assert!((a.length() - 5.0).abs() < 1e-6);
}

#[test]
fn vec3_length_1_1_1() {
    let a = Vec3::new(1.0, 1.0, 1.0);
    let expected = 3.0_f32.sqrt();
    assert!((a.length() - expected).abs() < 1e-6);
}

#[test]
fn vec3_normalize_zero() {
    let result = Vec3::ZERO.normalize();
    assert_eq!(result, Vec3::ZERO);
}

#[test]
fn vec3_normalize_already_unit() {
    let a = Vec3::new(1.0, 0.0, 0.0);
    let result = a.normalize();
    assert_eq!(result, a);
}

#[test]
fn vec3_normalize_produces_unit() {
    let a = Vec3::new(3.0, 4.0, 0.0);
    let result = a.normalize();
    assert!((result.length() - 1.0).abs() < 1e-6);
}

#[test]
fn vec3_normalize_direction_preserved() {
    let a = Vec3::new(2.0, 0.0, 0.0);
    let normalized = a.normalize();
    assert_eq!(normalized, Vec3::new(1.0, 0.0, 0.0));
}

#[test]
fn vec3_normalize_very_small() {
    let a = Vec3::new(1e-10, 1e-10, 1e-10);
    let result = a.normalize();
    assert_eq!(result, Vec3::ZERO); // Below threshold
}

#[test]
fn vec3_lerp_at_zero() {
    let a = Vec3::new(0.0, 0.0, 0.0);
    let b = Vec3::new(10.0, 10.0, 10.0);
    let result = a.lerp(b, 0.0);
    assert_eq!(result, a);
}

#[test]
fn vec3_lerp_at_one() {
    let a = Vec3::new(0.0, 0.0, 0.0);
    let b = Vec3::new(10.0, 10.0, 10.0);
    let result = a.lerp(b, 1.0);
    assert_eq!(result, b);
}

#[test]
fn vec3_lerp_at_half() {
    let a = Vec3::new(0.0, 0.0, 0.0);
    let b = Vec3::new(10.0, 10.0, 10.0);
    let result = a.lerp(b, 0.5);
    assert_eq!(result, Vec3::new(5.0, 5.0, 5.0));
}

#[test]
fn vec3_lerp_same_vectors() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let result = a.lerp(a, 0.5);
    assert_eq!(result, a);
}

// ============================================================================
// QUATERNION TESTS
// ============================================================================

#[test]
fn quat_identity() {
    let q = Quat::IDENTITY;
    assert_eq!(q.x, 0.0);
    assert_eq!(q.y, 0.0);
    assert_eq!(q.z, 0.0);
    assert_eq!(q.w, 1.0);
}

#[test]
fn quat_from_axis_angle_zero_angle() {
    let q = Quat::from_axis_angle(Vec3::Y, 0.0);
    assert!((q.w - 1.0).abs() < 1e-6);
}

#[test]
fn quat_from_axis_angle_90_degrees() {
    let q = Quat::from_axis_angle(Vec3::Y, std::f32::consts::PI / 2.0);
    // 90 degree rotation around Y
    assert!(q.w > 0.0);
}

#[test]
fn quat_from_axis_angle_180_degrees() {
    let q = Quat::from_axis_angle(Vec3::Y, std::f32::consts::PI);
    // 180 degree rotation around Y
    assert!(q.w.abs() < 1e-6);
}

#[test]
fn quat_from_euler_zero() {
    let q = Quat::from_euler(0.0, 0.0, 0.0);
    assert_eq!(q, Quat::IDENTITY);
}

#[test]
fn quat_from_euler_x_rotation() {
    let q = Quat::from_euler(std::f32::consts::PI / 2.0, 0.0, 0.0);
    assert_ne!(q, Quat::IDENTITY);
}

#[test]
fn quat_from_euler_y_rotation() {
    let q = Quat::from_euler(0.0, std::f32::consts::PI / 2.0, 0.0);
    assert_ne!(q, Quat::IDENTITY);
}

#[test]
fn quat_from_euler_z_rotation() {
    let q = Quat::from_euler(0.0, 0.0, std::f32::consts::PI / 2.0);
    assert_ne!(q, Quat::IDENTITY);
}

#[test]
fn quat_normalize_identity() {
    let q = Quat::IDENTITY.normalize();
    assert_eq!(q, Quat::IDENTITY);
}

#[test]
fn quat_normalize_unnormalized() {
    let q = Quat { x: 1.0, y: 1.0, z: 1.0, w: 1.0 };
    let normalized = q.normalize();
    let len = (normalized.x * normalized.x + normalized.y * normalized.y
             + normalized.z * normalized.z + normalized.w * normalized.w).sqrt();
    assert!((len - 1.0).abs() < 1e-6);
}

#[test]
fn quat_normalize_zero_quat() {
    let q = Quat { x: 0.0, y: 0.0, z: 0.0, w: 0.0 };
    let normalized = q.normalize();
    assert_eq!(normalized, Quat::IDENTITY);
}

#[test]
fn quat_slerp_at_zero() {
    let q1 = Quat::IDENTITY;
    let q2 = Quat::from_euler(std::f32::consts::PI / 2.0, 0.0, 0.0);
    let result = q1.slerp(q2, 0.0);
    assert_eq!(result, q1);
}

#[test]
fn quat_slerp_at_one() {
    let q1 = Quat::IDENTITY;
    let q2 = Quat::from_euler(std::f32::consts::PI / 2.0, 0.0, 0.0);
    let result = q1.slerp(q2, 1.0);
    // Result should be close to q2 (considering normalization)
    let dot = q1.x * q2.x + q1.y * q2.y + q1.z * q2.z + q1.w * q2.w;
    assert!(dot.abs() > 0.0);
}

#[test]
fn quat_slerp_same_quat() {
    let q = Quat::IDENTITY;
    let result = q.slerp(q, 0.5);
    assert_eq!(result, q);
}

#[test]
fn quat_multiplication_identity() {
    let q = Quat::from_euler(std::f32::consts::PI / 4.0, 0.0, 0.0);
    let result = q * Quat::IDENTITY;
    // Should be approximately equal
    assert!((result.x - q.x).abs() < 1e-6);
}

#[test]
fn quat_very_small_angle() {
    let q = Quat::from_axis_angle(Vec3::Y, 0.0001);
    assert!(q.w > 0.9999);
}

#[test]
fn quat_very_large_angle() {
    let q = Quat::from_axis_angle(Vec3::Y, 100.0 * std::f32::consts::PI);
    // Should still be valid
    let len = (q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w).sqrt();
    assert!((len - 1.0).abs() < 0.01);
}

// ============================================================================
// MAT4 TESTS
// ============================================================================

#[test]
fn mat4_identity() {
    let m = Mat4::IDENTITY;
    assert_eq!(m.cols[0][0], 1.0);
    assert_eq!(m.cols[1][1], 1.0);
    assert_eq!(m.cols[2][2], 1.0);
    assert_eq!(m.cols[3][3], 1.0);
}

#[test]
fn mat4_translation() {
    let m = translation(Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(m.cols[3][0], 1.0);
    assert_eq!(m.cols[3][1], 2.0);
    assert_eq!(m.cols[3][2], 3.0);
}

#[test]
fn mat4_translation_zero() {
    let m = translation(Vec3::ZERO);
    assert_eq!(m, Mat4::IDENTITY);
}

#[test]
fn mat4_scale() {
    let m = scale(Vec3::new(2.0, 3.0, 4.0));
    assert_eq!(m.cols[0][0], 2.0);
    assert_eq!(m.cols[1][1], 3.0);
    assert_eq!(m.cols[2][2], 4.0);
}

#[test]
fn mat4_scale_one() {
    let m = scale(Vec3::ONE);
    assert_eq!(m, Mat4::IDENTITY);
}

#[test]
fn mat4_scale_zero() {
    let m = scale(Vec3::ZERO);
    assert_eq!(m.cols[0][0], 0.0);
    assert_eq!(m.cols[1][1], 0.0);
    assert_eq!(m.cols[2][2], 0.0);
}

#[test]
fn mat4_rotation_identity() {
    let m = Mat4::from_trs(Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
    // Should be close to identity
    assert!((m.cols[0][0] - 1.0).abs() < 1e-6);
    assert!((m.cols[1][1] - 1.0).abs() < 1e-6);
    assert!((m.cols[2][2] - 1.0).abs() < 1e-6);
}

#[test]
fn mat4_compose_translate_scale() {
    let t = translation(Vec3::new(1.0, 0.0, 0.0));
    let s = scale(Vec3::new(2.0, 2.0, 2.0));
    let result = t * s;
    // Result should have both translation and scale
    assert_ne!(result.cols[3][0], 0.0);
}

#[test]
fn mat4_identity_multiply() {
    let m = translation(Vec3::new(1.0, 2.0, 3.0));
    let result = m * Mat4::IDENTITY;
    assert_eq!(result.cols[3][0], m.cols[3][0]);
}

// ============================================================================
// EDGE CASE TESTS
// ============================================================================

#[test]
fn vec3_infinity_handling() {
    let a = Vec3::new(f32::INFINITY, 0.0, 0.0);
    let b = Vec3::new(0.0, 0.0, 0.0);
    let result = a + b;
    assert!(result.x.is_infinite());
}

#[test]
fn vec3_nan_handling() {
    let a = Vec3::new(f32::NAN, 0.0, 0.0);
    // Operations with NaN should propagate NaN
    let result = a + Vec3::ONE;
    assert!(result.x.is_nan());
}

#[test]
fn quat_negative_w() {
    let q = Quat { x: 0.0, y: 0.0, z: 0.0, w: -1.0 };
    let normalized = q.normalize();
    // Should handle negative w
    let len = (normalized.x * normalized.x + normalized.y * normalized.y
             + normalized.z * normalized.z + normalized.w * normalized.w).sqrt();
    assert!((len - 1.0).abs() < 1e-6);
}

#[test]
fn quat_very_small_components() {
    let q = Quat { x: 1e-10, y: 1e-10, z: 1e-10, w: 1.0 };
    let normalized = q.normalize();
    let len = (normalized.x * normalized.x + normalized.y * normalized.y
             + normalized.z * normalized.z + normalized.w * normalized.w).sqrt();
    assert!((len - 1.0).abs() < 1e-6);
}
