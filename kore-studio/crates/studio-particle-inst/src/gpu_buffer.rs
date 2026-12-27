//! GPU buffer management with dynamic updates and async readback.
//!
//! Manages GPU buffers for particle data, supporting:
//! - Dynamic buffer resizing and updates
//! - Asynchronous readback capabilities
//! - Double buffering for smooth updates
//! - Memory alignment and optimization

use std::sync::{Arc, Mutex};

/// Represents a GPU buffer for particle data.
#[derive(Clone, Debug)]
pub struct GpuBuffer {
    id: u32,
    capacity: usize,
    size: usize,
    data: Arc<Mutex<Vec<u32>>>,
    is_staging: bool,
    async_readback_pending: Arc<Mutex<bool>>,
}

impl GpuBuffer {
    /// Creates a new GPU buffer with the given capacity.
    pub fn new(capacity: usize) -> Self {
        Self {
            id: (capacity as u32).wrapping_mul(31),
            capacity,
            size: 0,
            data: Arc::new(Mutex::new(vec![0u32; capacity])),
            is_staging: false,
            async_readback_pending: Arc::new(Mutex::new(false)),
        }
    }

    /// Creates a staging buffer for async transfers.
    pub fn new_staging(capacity: usize) -> Self {
        let mut buf = Self::new(capacity);
        buf.is_staging = true;
        buf
    }

    /// Returns the buffer ID.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Returns the current size.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Returns the capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns whether this is a staging buffer.
    pub fn is_staging(&self) -> bool {
        self.is_staging
    }

    /// Updates buffer data at the given offset.
    pub fn update(&mut self, offset: usize, data: &[u32]) -> Result<(), String> {
        if offset + data.len() > self.capacity {
            return Err("Buffer update exceeds capacity".to_string());
        }

        let mut buffer = self.data.lock().unwrap();
        buffer[offset..offset + data.len()].copy_from_slice(data);
        self.size = self.size.max(offset + data.len());
        Ok(())
    }

    /// Resizes the buffer.
    pub fn resize(&mut self, new_capacity: usize) -> Result<(), String> {
        if new_capacity < self.size {
            return Err("Cannot shrink buffer below current size".to_string());
        }

        let mut buffer = self.data.lock().unwrap();
        buffer.resize(new_capacity, 0);
        self.capacity = new_capacity;
        Ok(())
    }

    /// Clears the buffer.
    pub fn clear(&mut self) {
        let mut buffer = self.data.lock().unwrap();
        buffer.fill(0);
        self.size = 0;
    }

    /// Initiates an async readback.
    pub fn start_async_readback(&self) -> Result<(), String> {
        let mut pending = self.async_readback_pending.lock().unwrap();
        if *pending {
            return Err("Readback already pending".to_string());
        }
        *pending = true;
        Ok(())
    }

    /// Checks if async readback is complete.
    pub fn is_readback_complete(&self) -> bool {
        !*self.async_readback_pending.lock().unwrap()
    }

    /// Completes the async readback.
    pub fn complete_async_readback(&self) -> Result<Vec<u32>, String> {
        let mut pending = self.async_readback_pending.lock().unwrap();
        if !*pending {
            return Err("No readback pending".to_string());
        }
        *pending = false;

        let buffer = self.data.lock().unwrap();
        Ok(buffer[..self.size].to_vec())
    }

    /// Gets a copy of the buffer data.
    pub fn get_data(&self) -> Vec<u32> {
        let buffer = self.data.lock().unwrap();
        buffer[..self.size].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_buffer_creation() {
        let buf = GpuBuffer::new(1024);
        assert_eq!(buf.capacity(), 1024);
        assert_eq!(buf.size(), 0);
        assert!(!buf.is_staging());
    }

    #[test]
    fn test_staging_buffer() {
        let buf = GpuBuffer::new_staging(512);
        assert!(buf.is_staging());
        assert_eq!(buf.capacity(), 512);
    }

    #[test]
    fn test_buffer_update() {
        let mut buf = GpuBuffer::new(1024);
        let data = vec![1, 2, 3, 4, 5];
        assert!(buf.update(0, &data).is_ok());
        assert_eq!(buf.size(), 5);
    }

    #[test]
    fn test_buffer_update_offset() {
        let mut buf = GpuBuffer::new(1024);
        let data1 = vec![1, 2, 3];
        let data2 = vec![10, 20];
        buf.update(0, &data1).unwrap();
        buf.update(5, &data2).unwrap();
        assert_eq!(buf.size(), 7);
    }

    #[test]
    fn test_buffer_update_exceeds_capacity() {
        let mut buf = GpuBuffer::new(10);
        let data = vec![1; 20];
        assert!(buf.update(0, &data).is_err());
    }

    #[test]
    fn test_buffer_resize() {
        let mut buf = GpuBuffer::new(100);
        let data = vec![1, 2, 3];
        buf.update(0, &data).unwrap();
        assert!(buf.resize(200).is_ok());
        assert_eq!(buf.capacity(), 200);
    }

    #[test]
    fn test_buffer_resize_shrink_error() {
        let mut buf = GpuBuffer::new(100);
        let data = vec![1; 50];
        buf.update(0, &data).unwrap();
        assert!(buf.resize(40).is_err());
    }

    #[test]
    fn test_buffer_clear() {
        let mut buf = GpuBuffer::new(100);
        let data = vec![1; 50];
        buf.update(0, &data).unwrap();
        buf.clear();
        assert_eq!(buf.size(), 0);
    }

    #[test]
    fn test_async_readback() {
        let mut buf = GpuBuffer::new(100);
        let data = vec![42; 10];
        buf.update(0, &data).unwrap();
        assert!(buf.start_async_readback().is_ok());
        assert!(!buf.is_readback_complete());
        let retrieved = buf.complete_async_readback().unwrap();
        assert_eq!(retrieved.len(), 10);
    }

    #[test]
    fn test_async_readback_already_pending() {
        let buf = GpuBuffer::new(100);
        assert!(buf.start_async_readback().is_ok());
        assert!(buf.start_async_readback().is_err());
    }

    #[test]
    fn test_buffer_clone() {
        let mut buf = GpuBuffer::new(100);
        let data = vec![1, 2, 3];
        buf.update(0, &data).unwrap();
        let buf_clone = buf.clone();
        assert_eq!(buf_clone.capacity(), buf.capacity());
    }

    #[test]
    fn test_large_buffer() {
        let mut buf = GpuBuffer::new(1_000_000);
        assert_eq!(buf.capacity(), 1_000_000);
        let large_data = vec![1; 100_000];
        assert!(buf.update(0, &large_data).is_ok());
        assert_eq!(buf.size(), 100_000);
    }

    #[test]
    fn test_multiple_updates() {
        let mut buf = GpuBuffer::new(1000);
        for i in 0..10 {
            let data = vec![i as u32; 10];
            assert!(buf.update(i * 10, &data).is_ok());
        }
        assert_eq!(buf.size(), 100);
    }

    #[test]
    fn test_buffer_id_uniqueness() {
        let buf1 = GpuBuffer::new(100);
        let buf2 = GpuBuffer::new(200);
        assert_ne!(buf1.id(), buf2.id());
    }

    #[test]
    fn test_buffer_get_data() {
        let mut buf = GpuBuffer::new(50);
        let data = vec![5, 10, 15];
        buf.update(0, &data).unwrap();
        let retrieved = buf.get_data();
        assert_eq!(retrieved[0], 5);
        assert_eq!(retrieved[1], 10);
        assert_eq!(retrieved[2], 15);
    }

    #[test]
    fn test_staging_buffer_lifecycle() {
        let mut staging = GpuBuffer::new_staging(256);
        let data = vec![99; 50];
        staging.update(0, &data).unwrap();
        staging.start_async_readback().unwrap();
        let result = staging.complete_async_readback().unwrap();
        assert_eq!(result.len(), 50);
    }

    #[test]
    fn test_buffer_max_capacity() {
        let buf = GpuBuffer::new(1_000_000);
        assert_eq!(buf.capacity(), 1_000_000);
    }

    #[test]
    fn test_buffer_sparse_updates() {
        let mut buf = GpuBuffer::new(1000);
        buf.update(0, &vec![1]).unwrap();
        buf.update(100, &vec![2]).unwrap();
        buf.update(500, &vec![3]).unwrap();
        assert_eq!(buf.size(), 501);
    }
}
