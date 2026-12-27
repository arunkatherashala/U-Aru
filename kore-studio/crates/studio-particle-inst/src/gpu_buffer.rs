//! GPU buffer management with dynamic updates and async readback.

use std::sync::{Arc, Mutex};

/// GPU buffer for particle data.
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

    pub fn new_staging(capacity: usize) -> Self {
        let mut buf = Self::new(capacity);
        buf.is_staging = true;
        buf
    }

    pub fn id(&self) -> u32 { self.id }
    pub fn size(&self) -> usize { self.size }
    pub fn capacity(&self) -> usize { self.capacity }
    pub fn is_staging(&self) -> bool { self.is_staging }

    pub fn update(&mut self, offset: usize, data: &[u32]) -> Result<(), String> {
        if offset + data.len() > self.capacity {
            return Err("Exceeds capacity".to_string());
        }
        let mut buffer = self.data.lock().unwrap();
        buffer[offset..offset + data.len()].copy_from_slice(data);
        self.size = self.size.max(offset + data.len());
        Ok(())
    }

    pub fn resize(&mut self, new_capacity: usize) -> Result<(), String> {
        if new_capacity < self.size {
            return Err("Shrink below size".to_string());
        }
        let mut buffer = self.data.lock().unwrap();
        buffer.resize(new_capacity, 0);
        self.capacity = new_capacity;
        Ok(())
    }

    pub fn clear(&mut self) {
        let mut buffer = self.data.lock().unwrap();
        buffer.fill(0);
        self.size = 0;
    }

    pub fn start_async_readback(&self) -> Result<(), String> {
        let mut pending = self.async_readback_pending.lock().unwrap();
        if *pending {
            return Err("Already pending".to_string());
        }
        *pending = true;
        Ok(())
    }

    pub fn is_readback_complete(&self) -> bool {
        !*self.async_readback_pending.lock().unwrap()
    }

    pub fn complete_async_readback(&self) -> Result<Vec<u32>, String> {
        let mut pending = self.async_readback_pending.lock().unwrap();
        if !*pending {
            return Err("Not pending".to_string());
        }
        *pending = false;
        let buffer = self.data.lock().unwrap();
        Ok(buffer[..self.size].to_vec())
    }

    pub fn get_data(&self) -> Vec<u32> {
        let buffer = self.data.lock().unwrap();
        buffer[..self.size].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new() { let b = GpuBuffer::new(100); assert_eq!(b.capacity(), 100); }

    #[test]
    fn test_staging() { let b = GpuBuffer::new_staging(50); assert!(b.is_staging()); }

    #[test]
    fn test_update() { let mut b = GpuBuffer::new(100); assert!(b.update(0, &vec![1,2]).is_ok()); }

    #[test]
    fn test_exceeds() { let mut b = GpuBuffer::new(10); assert!(b.update(0, &vec![1; 20]).is_err()); }

    #[test]
    fn test_resize() { let mut b = GpuBuffer::new(50); assert!(b.resize(100).is_ok()); }

    #[test]
    fn test_resize_fail() { let mut b = GpuBuffer::new(50); b.update(0, &vec![1; 40]).unwrap(); assert!(b.resize(30).is_err()); }

    #[test]
    fn test_clear() { let mut b = GpuBuffer::new(50); b.update(0, &vec![1; 20]).unwrap(); b.clear(); assert_eq!(b.size(), 0); }

    #[test]
    fn test_async() { let mut b = GpuBuffer::new(50); b.update(0, &vec![1; 10]).unwrap(); assert!(b.start_async_readback().is_ok()); }

    #[test]
    fn test_async_twice() { let b = GpuBuffer::new(50); b.start_async_readback().unwrap(); assert!(b.start_async_readback().is_err()); }

    #[test]
    fn test_large() { let mut b = GpuBuffer::new(1_000_000); assert_eq!(b.capacity(), 1_000_000); }

    #[test]
    fn test_clone() { let b = GpuBuffer::new(100); let c = b.clone(); assert_eq!(b.capacity(), c.capacity()); }

    #[test]
    fn test_update_offset() { let mut b = GpuBuffer::new(100); b.update(0, &vec![1,2]).unwrap(); b.update(10, &vec![3,4]).unwrap(); assert!(b.size() >= 12); }

    #[test]
    fn test_complete_readback() { let mut b = GpuBuffer::new(50); b.update(0, &vec![42; 10]).unwrap(); b.start_async_readback().unwrap(); let _ = b.complete_async_readback().unwrap(); assert!(b.is_readback_complete()); }

    #[test]
    fn test_id_unique() { let b1 = GpuBuffer::new(100); let b2 = GpuBuffer::new(200); assert_ne!(b1.id(), b2.id()); }

    #[test]
    fn test_data_integrity() { let mut b = GpuBuffer::new(100); b.update(0, &vec![5, 10, 15]).unwrap(); let d = b.get_data(); assert_eq!(d[0], 5); }
}
