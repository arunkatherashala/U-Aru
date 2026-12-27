//! Studio Testing Framework
//!
//! A comprehensive testing system for KORE Studio with utilities for:
//! - Unit tests
//! - Integration tests
//! - Test fixtures
//! - Custom assertions

pub mod assertions;
pub mod fixtures;
pub mod integration;
pub mod unit_tests;

pub use assertions::*;
pub use fixtures::*;
pub use integration::*;
pub use unit_tests::*;
