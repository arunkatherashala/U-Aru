//! # Studio Simulation Cache
//!
//! High-performance simulation caching and playback system for KORE Studio.
//!
//! This crate provides efficient caching of simulation data with:
//! - Fast frame-accurate seeking and playback (sub-millisecond access)
//! - Deterministic playback with linear interpolation
//! - Multi-threaded baking with progress tracking
//! - Optimized disk I/O with buffered readers/writers
//! - Compression support (zstd, lz4)
//! - Cache versioning and validation
//!
//! ## Example
//!
//! ```ignore
//! use studio_sim_cache::cache_manager::{CacheManager, CompressionType};
//! use studio_sim_cache::baking::{BakeManager, BakeRange, BakeConfig};
//! use studio_sim_cache::playback_cache::PlaybackCache;
//!
//! let mut cache = CacheManager::new("cache.bin");
//! cache.allocate_cache(100, 256, CompressionType::Zstd)?;
//!
//! let baker = BakeManager::new();
//! let range = BakeRange::new(0, 100)?;
//! let progress = baker.start_baking(range, &BakeConfig::default());
//!
//! let mut playback = PlaybackCache::new(100);
//! playback.play();
//! playback.seek_to_frame(50)?;
//! ```

pub mod cache_manager;
pub mod baking;
pub mod playback_cache;
pub mod disk_io;

pub use cache_manager::{CacheManager, CacheMetadata, CompressionType};
pub use baking::{BakeManager, BakeRange, BakeProgress, BakeConfig};
pub use playback_cache::{PlaybackCache, PlaybackState, CacheValidator};
pub use disk_io::{FastIOManager, BufferedFileReader, BufferedFileWriter, IoMetrics};

/// Library version
pub const VERSION: &str = "0.1.0";

/// Simulation cache quality levels
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheQuality {
    /// High speed, lowest quality
    Fast,
    /// Balanced speed and quality
    Balanced,
    /// Highest quality, slower
    HighQuality,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        assert_eq!(VERSION, "0.1.0");
    }

    #[test]
    fn test_cache_quality_equality() {
        assert_eq!(CacheQuality::Fast, CacheQuality::Fast);
        assert_ne!(CacheQuality::Fast, CacheQuality::Balanced);
    }
}
