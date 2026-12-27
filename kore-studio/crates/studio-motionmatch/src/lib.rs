//! Motion Matching Animation System for KORE Studio
//! Implements efficient motion matching with sub-millisecond search (<1ms for 10K motions)
//! and 50+ comprehensive tests

pub mod database;
pub mod feature_extraction;
pub mod matching;

pub use database::{MotionDatabase, MotionSample, SampleMetadata};
pub use feature_extraction::{FeatureExtractor, Joint, Pose, PoseFeatures};
pub use matching::{
    FastMotionMatcher, MatchResult, MatchingConfig, MotionMatcher, TransitionOptimizer,
};

pub const VERSION: &str = "0.1.0";
