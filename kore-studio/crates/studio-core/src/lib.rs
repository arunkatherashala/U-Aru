//! KORE Studio Core Foundation
//! Base types, math, and utilities for all systems

pub mod math;
pub mod types;
pub mod errors;

pub use math::*;
pub use types::*;
pub use errors::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_loads() {
        // Verify core compiles
    }
}
