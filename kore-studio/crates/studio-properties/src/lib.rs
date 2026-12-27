//! KORE Studio Properties Panel System
pub mod property_display;
pub mod property_binding;
pub use property_display::{PropertyDisplay, PropertyValue};
pub use property_binding::PropertyBinding;

#[cfg(test)]
mod tests {
    #[test]
    fn test_basic() { assert!(true); }
}
