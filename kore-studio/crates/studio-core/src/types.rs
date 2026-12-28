//! Core types
use serde::{Serialize, Deserialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u64);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityName(pub String);

impl fmt::Display for EntityName {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entity_id_eq() {
        assert_eq!(EntityId(1), EntityId(1));
        assert_ne!(EntityId(1), EntityId(2));
    }
    #[test]
    fn entity_name_display() {
        let name = EntityName("test".to_string());
        assert_eq!(format!("{}", name), "test");
    }
}
