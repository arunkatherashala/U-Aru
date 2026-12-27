//! KORE Studio Performance System
//!
//! A comprehensive performance optimization library providing profiling,
//! optimization strategies, caching mechanisms, and compression utilities.
//!
//! ## Modules
//!
//! - [`profiling`]: Profiling and measurement tools
//! - [`optimization`]: Optimization techniques and strategies
//! - [`caching`]: Various caching mechanisms (LRU, multi-level, write-through)
//! - [`compression`]: Data compression algorithms (RLE, delta, varint)

pub mod caching;
pub mod compression;
pub mod optimization;
pub mod profiling;

pub use caching::{LruCache, MultiLevelCache, WriteThroughCache};
pub use compression::{DeltaEncoding, DictionaryCompression, RunLengthCompression, VarIntEncoding};
pub use optimization::{
    CacheAwareOptimizer, DeadCodeEliminator, LoopOptimizer, MemoryAlignmentOptimizer,
    VectorizationHints,
};
pub use profiling::{ProfileMetrics, ProfileScope, Profiler};
