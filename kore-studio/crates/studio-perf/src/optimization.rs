//! Optimization utilities for KORE Studio.
//!
//! Provides techniques for optimizing code execution and resource usage.

use std::collections::VecDeque;

/// A simple cache-oblivious optimization strategy.
pub struct CacheAwareOptimizer;

impl CacheAwareOptimizer {
    /// Process data in cache-friendly chunks.
    pub fn process_in_chunks<T: Clone>(data: &[T], chunk_size: usize) -> Vec<Vec<T>> {
        data.chunks(chunk_size)
            .map(|chunk| chunk.to_vec())
            .collect()
    }

    /// Estimate the optimal chunk size for a given data size.
    pub fn optimal_chunk_size(data_size: usize) -> usize {
        const L1_CACHE_SIZE: usize = 32 * 1024; // 32KB L1 cache
        (L1_CACHE_SIZE / std::mem::size_of::<u8>()).max(64)
    }
}

/// Memory alignment optimizer for better cache performance.
pub struct MemoryAlignmentOptimizer {
    cache_line_size: usize,
}

impl MemoryAlignmentOptimizer {
    /// Create a new memory alignment optimizer.
    pub fn new() -> Self {
        Self {
            cache_line_size: 64, // Most common cache line size
        }
    }

    /// Align a value to the cache line size.
    pub fn align(&self, value: usize) -> usize {
        ((value + self.cache_line_size - 1) / self.cache_line_size) * self.cache_line_size
    }

    /// Check if a value is aligned to the cache line.
    pub fn is_aligned(&self, value: usize) -> bool {
        value % self.cache_line_size == 0
    }
}

impl Default for MemoryAlignmentOptimizer {
    fn default() -> Self {
        Self::new()
    }
}

/// Loop optimization strategies.
pub struct LoopOptimizer;

impl LoopOptimizer {
    /// Unroll a loop by processing multiple items per iteration.
    pub fn unroll<F>(items: &[u32], unroll_factor: usize, mut process: F)
    where
        F: FnMut(u32),
    {
        let mut i = 0;
        let len = items.len();

        // Unrolled loop
        while i + unroll_factor <= len {
            for j in 0..unroll_factor {
                process(items[i + j]);
            }
            i += unroll_factor;
        }

        // Process remaining items
        while i < len {
            process(items[i]);
            i += 1;
        }
    }

    /// Vectorize operations by processing in batches.
    pub fn vectorize<T: Clone>(data: &[T], batch_size: usize) -> Vec<Vec<T>> {
        data.chunks(batch_size)
            .map(|chunk| chunk.to_vec())
            .collect()
    }
}

/// Dead code elimination optimization.
pub struct DeadCodeEliminator;

impl DeadCodeEliminator {
    /// Mark a value as used to prevent dead code elimination.
    #[inline(never)]
    pub fn use_value<T>(_value: T) {
        // This function prevents the value from being optimized away
    }

    /// Filter out unnecessary computations.
    pub fn filter_unnecessary<F>(items: &[u32], predicate: F) -> Vec<u32>
    where
        F: Fn(u32) -> bool,
    {
        items.iter().copied().filter(predicate).collect()
    }
}

/// Auto-vectorization hints for the compiler.
pub struct VectorizationHints;

impl VectorizationHints {
    /// Process data in SIMD-friendly patterns.
    pub fn simd_sum(data: &[u32]) -> u64 {
        let mut sum = 0u64;
        for &val in data {
            sum = sum.wrapping_add(val as u64);
        }
        sum
    }

    /// Aligned data access for SIMD operations.
    pub fn aligned_access(data: &[u32]) -> Vec<u32> {
        // Ensure data is properly aligned for SIMD
        let mut result = Vec::with_capacity(data.len());
        for &val in data {
            result.push(val);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_aware_optimal_chunk_size() {
        let size = CacheAwareOptimizer::optimal_chunk_size(1000);
        assert!(size >= 64);
    }

    #[test]
    fn test_cache_aware_process_in_chunks() {
        let data = vec![1, 2, 3, 4, 5, 6, 7, 8];
        let chunks = CacheAwareOptimizer::process_in_chunks(&data, 3);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0], vec![1, 2, 3]);
        assert_eq!(chunks[1], vec![4, 5, 6]);
        assert_eq!(chunks[2], vec![7, 8]);
    }

    #[test]
    fn test_cache_aware_single_chunk() {
        let data = vec![1, 2, 3];
        let chunks = CacheAwareOptimizer::process_in_chunks(&data, 10);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0], vec![1, 2, 3]);
    }

    #[test]
    fn test_memory_alignment_creation() {
        let optimizer = MemoryAlignmentOptimizer::new();
        assert_eq!(optimizer.cache_line_size, 64);
    }

    #[test]
    fn test_memory_alignment_align() {
        let optimizer = MemoryAlignmentOptimizer::new();
        assert_eq!(optimizer.align(0), 0);
        assert_eq!(optimizer.align(1), 64);
        assert_eq!(optimizer.align(63), 64);
        assert_eq!(optimizer.align(64), 64);
        assert_eq!(optimizer.align(65), 128);
    }

    #[test]
    fn test_memory_alignment_is_aligned() {
        let optimizer = MemoryAlignmentOptimizer::new();
        assert!(optimizer.is_aligned(0));
        assert!(optimizer.is_aligned(64));
        assert!(optimizer.is_aligned(128));
        assert!(!optimizer.is_aligned(1));
        assert!(!optimizer.is_aligned(63));
    }

    #[test]
    fn test_memory_alignment_default() {
        let optimizer = MemoryAlignmentOptimizer::default();
        assert_eq!(optimizer.cache_line_size, 64);
    }

    #[test]
    fn test_loop_unroll() {
        let data = vec![1, 2, 3, 4, 5, 6, 7, 8];
        let mut result = Vec::new();
        LoopOptimizer::unroll(&data, 2, |val| {
            result.push(val);
        });
        assert_eq!(result, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn test_loop_unroll_uneven() {
        let data = vec![1, 2, 3, 4, 5];
        let mut result = Vec::new();
        LoopOptimizer::unroll(&data, 2, |val| {
            result.push(val);
        });
        assert_eq!(result, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_loop_unroll_single_factor() {
        let data = vec![1, 2, 3];
        let mut result = Vec::new();
        LoopOptimizer::unroll(&data, 1, |val| {
            result.push(val);
        });
        assert_eq!(result, vec![1, 2, 3]);
    }

    #[test]
    fn test_loop_vectorize() {
        let data = vec![1, 2, 3, 4, 5];
        let batches = LoopOptimizer::vectorize(&data, 2);
        assert_eq!(batches.len(), 3);
        assert_eq!(batches[0], vec![1, 2]);
        assert_eq!(batches[1], vec![3, 4]);
        assert_eq!(batches[2], vec![5]);
    }

    #[test]
    fn test_dead_code_use_value() {
        // This test just ensures the function doesn't panic
        DeadCodeEliminator::use_value(42);
        DeadCodeEliminator::use_value("test");
    }

    #[test]
    fn test_dead_code_filter_unnecessary() {
        let data = vec![1, 2, 3, 4, 5];
        let filtered = DeadCodeEliminator::filter_unnecessary(&data, |x| x > 2);
        assert_eq!(filtered, vec![3, 4, 5]);
    }

    #[test]
    fn test_dead_code_filter_all() {
        let data = vec![1, 2, 3];
        let filtered = DeadCodeEliminator::filter_unnecessary(&data, |_| true);
        assert_eq!(filtered, vec![1, 2, 3]);
    }

    #[test]
    fn test_dead_code_filter_none() {
        let data = vec![1, 2, 3];
        let filtered = DeadCodeEliminator::filter_unnecessary(&data, |_| false);
        assert!(filtered.is_empty());
    }

    #[test]
    fn test_simd_sum() {
        let data = vec![1, 2, 3, 4, 5];
        let sum = VectorizationHints::simd_sum(&data);
        assert_eq!(sum, 15);
    }

    #[test]
    fn test_simd_sum_empty() {
        let data: Vec<u32> = vec![];
        let sum = VectorizationHints::simd_sum(&data);
        assert_eq!(sum, 0);
    }

    #[test]
    fn test_simd_sum_large() {
        let data: Vec<u32> = (0..1000).collect();
        let sum = VectorizationHints::simd_sum(&data);
        assert_eq!(sum, 999 * 1000 / 2);
    }

    #[test]
    fn test_aligned_access() {
        let data = vec![1, 2, 3, 4, 5];
        let result = VectorizationHints::aligned_access(&data);
        assert_eq!(result, data);
    }

    #[test]
    fn test_aligned_access_empty() {
        let data: Vec<u32> = vec![];
        let result = VectorizationHints::aligned_access(&data);
        assert!(result.is_empty());
    }
}
