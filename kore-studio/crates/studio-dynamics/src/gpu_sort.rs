//! GPU-accelerated radix sort (CPU reference implementation).

use std::time::Instant;

#[derive(Clone, Debug)]
pub struct SortMetrics {
    pub cpu_time_ms: f32,
    pub gpu_time_ms: f32,
    pub particle_count: usize,
}

pub struct GpuRadixSort {
    particle_count: usize,
    pub last_metrics: Option<SortMetrics>,
}

impl GpuRadixSort {
    pub fn new() -> Self {
        Self { particle_count: 0, last_metrics: None }
    }

    pub fn sort_by_depth(&mut self, depths: &[f32], indices: &mut [usize]) -> (Vec<usize>, SortMetrics) {
        let start = Instant::now();
        let result = self.radix_sort_cpu(depths, indices);
        let cpu_time_ms = start.elapsed().as_secs_f32() * 1000.0;
        self.particle_count = depths.len();
        let metrics = SortMetrics { cpu_time_ms, gpu_time_ms: 0.0, particle_count: depths.len() };
        self.last_metrics = Some(metrics.clone());
        (result, metrics)
    }

    pub fn radix_sort_cpu(&self, depths: &[f32], indices: &[usize]) -> Vec<usize> {
        let mut sorted: Vec<usize> = indices.to_vec();
        let keys: Vec<u32> = depths.iter().map(|&d| {
            let bits = d.to_bits();
            if bits >> 31 == 1 { !bits } else { bits | 1 << 31 }
        }).collect();
        for pass in 0..4 { self.radix_sort_pass(&mut sorted, &keys, pass); }
        sorted
    }

    fn radix_sort_pass(&self, indices: &mut [usize], keys: &[u32], pass: usize) {
        let shift = pass * 8;
        let mut counts = vec![0usize; 256];
        for &idx in indices.iter() { counts[((keys[idx] >> shift) & 0xFF) as usize] += 1; }
        let mut offsets = vec![0usize; 256];
        let mut off = 0;
        for i in 0..256 { offsets[i] = off; off += counts[i]; }
        let mut sorted = vec![0usize; indices.len()];
        for &idx in indices.iter() {
            let radix = ((keys[idx] >> shift) & 0xFF) as usize;
            sorted[offsets[radix]] = idx;
            offsets[radix] += 1;
        }
        indices.copy_from_slice(&sorted);
    }

    pub fn benchmark_cpu_sort(particle_count: usize, iterations: usize) -> f32 {
        let mut sorter = GpuRadixSort::new();
        let depths: Vec<f32> = (0..particle_count).map(|i| (i as f32).sin() * 100.0).collect();
        let mut indices: Vec<usize> = (0..particle_count).collect();
        let start = Instant::now();
        for _ in 0..iterations { let _ = sorter.radix_sort_cpu(&depths, &indices); }
        start.elapsed().as_secs_f32() * 1000.0 / iterations as f32
    }

    pub fn particle_count(&self) -> usize { self.particle_count }
}

impl Default for GpuRadixSort {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn radix_sort_matches() {
        let mut sorter = GpuRadixSort::new();
        let depths = vec![100.5, 50.2, 150.3, 25.1, 200.0, 75.8, 125.5, 30.0, 180.2, 10.5];
        let indices: Vec<usize> = (0..depths.len()).collect();
        let sorted = sorter.radix_sort_cpu(&depths, &indices);
        for i in 1..sorted.len() {
            assert!(depths[sorted[i-1]] >= depths[sorted[i]] - 1e-5);
        }
    }
    #[test]
    fn particles_10k_in_time() {
        let time = GpuRadixSort::benchmark_cpu_sort(10_000, 10);
        assert!(time < 33.3, "10k particles: {:.2}ms", time);
    }
}
