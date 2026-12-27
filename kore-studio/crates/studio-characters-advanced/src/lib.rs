//! Advanced Character Generation and Rigging System for KORE Studio
pub mod generator;
pub mod rigging;
pub mod anatomy;
pub mod facial;

pub use generator::{CharacterGenerator, CharacterBlueprint, BodyType, Physique, generate_character, ParametricShape};
pub use rigging::{RiggingSystem, RigController, BoneTransform, WeightTable, apply_auto_rigging, WeightPainter};
pub use anatomy::{AnatomySystem, ProportionModel, ConstraintSystem, BodyConstraint, validate_proportions, apply_constraints};
pub use facial::{FacialAnimationSystem, FacialExpression, ExpressionPreset, animate_facial_expression};
