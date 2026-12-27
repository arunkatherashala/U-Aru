//! Custom assertions for testing Studio components

use glam::{Vec2, Vec3, Vec4, Quat, Mat4};

/// Custom assertion for floating point comparisons with epsilon tolerance
pub fn assert_float_approx(actual: f32, expected: f32, epsilon: f32) {
    assert!(
        (actual - expected).abs() < epsilon,
        "Float assertion failed: {} != {} (epsilon: {})",
        actual,
        expected,
        epsilon
    );
}

/// Assert that a Vec2 matches expected value with tolerance
pub fn assert_vec2_approx(actual: Vec2, expected: Vec2, epsilon: f32) {
    assert_float_approx(actual.x, expected.x, epsilon);
    assert_float_approx(actual.y, expected.y, epsilon);
}

/// Assert that a Vec3 matches expected value with tolerance
pub fn assert_vec3_approx(actual: Vec3, expected: Vec3, epsilon: f32) {
    assert_float_approx(actual.x, expected.x, epsilon);
    assert_float_approx(actual.y, expected.y, epsilon);
    assert_float_approx(actual.z, expected.z, epsilon);
}

/// Assert that a Vec4 matches expected value with tolerance
pub fn assert_vec4_approx(actual: Vec4, expected: Vec4, epsilon: f32) {
    assert_float_approx(actual.x, expected.x, epsilon);
    assert_float_approx(actual.y, expected.y, epsilon);
    assert_float_approx(actual.z, expected.z, epsilon);
    assert_float_approx(actual.w, expected.w, epsilon);
}

/// Assert that a Quat matches expected value with tolerance
pub fn assert_quat_approx(actual: Quat, expected: Quat, epsilon: f32) {
    assert_float_approx(actual.x, expected.x, epsilon);
    assert_float_approx(actual.y, expected.y, epsilon);
    assert_float_approx(actual.z, expected.z, epsilon);
    assert_float_approx(actual.w, expected.w, epsilon);
}

/// Assert that a Mat4 matches expected value with tolerance
pub fn assert_mat4_approx(actual: Mat4, expected: Mat4, epsilon: f32) {
    let a_cols = actual.to_cols_array();
    let e_cols = expected.to_cols_array();
    for (i, (a, e)) in a_cols.iter().zip(e_cols.iter()).enumerate() {
        assert_float_approx(*a, *e, epsilon);
    }
}

/// Assert that a value is within a range (inclusive)
pub fn assert_in_range<T: PartialOrd + std::fmt::Debug>(actual: T, min: T, max: T) {
    assert!(
        actual >= min && actual <= max,
        "Value {:?} not in range [{:?}, {:?}]",
        actual,
        min,
        max
    );
}

/// Assert that a collection is not empty
pub fn assert_not_empty<T>(collection: &[T]) {
    assert!(!collection.is_empty(), "Collection is empty");
}

/// Assert that two collections have the same length
pub fn assert_same_length<T, U>(collection1: &[T], collection2: &[U]) {
    assert_eq!(
        collection1.len(),
        collection2.len(),
        "Collections have different lengths"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_assert_float_approx_pass() {
        assert_float_approx(1.0, 1.001, 0.01);
    }

    #[test]
    fn test_assert_vec3_approx_pass() {
        assert_vec3_approx(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.001, 2.001, 3.001), 0.01);
    }

    #[test]
    fn test_assert_vec4_approx_pass() {
        assert_vec4_approx(Vec4::new(1.0, 2.0, 3.0, 4.0), Vec4::new(1.001, 2.001, 3.001, 4.001), 0.01);
    }

    #[test]
    fn test_assert_quat_approx_pass() {
        assert_quat_approx(
            Quat::from_xyzw(0.0, 0.0, 0.0, 1.0),
            Quat::from_xyzw(0.001, 0.001, 0.001, 1.001),
            0.01
        );
    }

    #[test]
    fn test_assert_mat4_approx_pass() {
        let mat1 = Mat4::IDENTITY;
        let mat2 = Mat4::IDENTITY;
        assert_mat4_approx(mat1, mat2, 0.01);
    }

    #[test]
    fn test_assert_in_range_valid() {
        assert_in_range(5, 0, 10);
    }

    #[test]
    fn test_assert_in_range_boundaries() {
        assert_in_range(0, 0, 10);
        assert_in_range(10, 0, 10);
    }

    #[test]
    fn test_assert_not_empty() {
        let vec = vec![1, 2, 3];
        assert_not_empty(&vec);
    }

    #[test]
    fn test_assert_same_length() {
        assert_same_length(&[1, 2, 3], &[1, 2, 3]);
    }

    #[test]
    fn test_vec2_approx() {
        assert_vec2_approx(Vec2::new(1.0, 2.0), Vec2::new(1.001, 2.001), 0.01);
    }
}
