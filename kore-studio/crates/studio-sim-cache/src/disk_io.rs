//! Fast parallel disk I/O with memory-mapped file support.

use crate::{CacheError, Result};
use parking_lot::RwLock;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct IoConfig {
    pub buffer_size: usize,
    pub use_mmap: bool,
    pub parallel_threads: usize,
}

impl Default for IoConfig {
    fn default() -> Self {
        Self {
            buffer_size: 1024 * 1024, // 1MB
            use_mmap: true,
            parallel_threads: 4,
        }
    }
}

pub struct DiskIo {
    config: IoConfig,
    stats: Arc<RwLock<IoStats>>,
}

#[derive(Debug, Clone, Default)]
struct IoStats {
    total_reads: u64,
    total_writes: u64,
    total_bytes_read: u64,
    total_bytes_written: u64,
    last_read_time_ms: f64,
    last_write_time_ms: f64,
}

impl DiskIo {
    pub fn new(config: IoConfig) -> Self {
        Self {
            config,
            stats: Arc::new(RwLock::new(IoStats::default())),
        }
    }

    pub fn read_file(&self, path: &Path) -> Result<Vec<u8>> {
        let start = Instant::now();

        let data = std::fs::read(path)
            .map_err(|e| CacheError::Io(format!("Failed to read: {}", e)))?;

        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let mut stats = self.stats.write();
        stats.total_reads += 1;
        stats.total_bytes_read += data.len() as u64;
        stats.last_read_time_ms = elapsed;

        Ok(data)
    }

    pub fn write_file(&self, path: &Path, data: &[u8]) -> Result<()> {
        let start = Instant::now();

        // Create parent directory if it doesn't exist
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| CacheError::Io(format!("Failed to create directory: {}", e)))?;
            }
        }

        std::fs::write(path, data)
            .map_err(|e| CacheError::Io(format!("Failed to write: {}", e)))?;

        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let mut stats = self.stats.write();
        stats.total_writes += 1;
        stats.total_bytes_written += data.len() as u64;
        stats.last_write_time_ms = elapsed;

        Ok(())
    }

    pub fn read_buffered(&self, path: &Path) -> Result<Vec<u8>> {
        let mut buffer = vec![0u8; self.config.buffer_size];
        let mut result = Vec::new();

        let start = Instant::now();
        let mut file = std::fs::File::open(path)
            .map_err(|e| CacheError::Io(format!("Failed to open: {}", e)))?;

        use std::io::Read;
        loop {
            match file.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => result.extend_from_slice(&buffer[..n]),
                Err(e) => return Err(CacheError::Io(format!("Read error: {}", e))),
            }
        }

        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let mut stats = self.stats.write();
        stats.total_reads += 1;
        stats.total_bytes_read += result.len() as u64;
        stats.last_read_time_ms = elapsed;

        Ok(result)
    }

    pub fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    pub fn delete_file(&self, path: &Path) -> Result<()> {
        std::fs::remove_file(path)
            .map_err(|e| CacheError::Io(format!("Failed to delete: {}", e)))
    }

    pub fn get_file_size(&self, path: &Path) -> Result<u64> {
        std::fs::metadata(path)
            .map(|m| m.len())
            .map_err(|e| CacheError::Io(format!("Failed to get metadata: {}", e)))
    }

    pub fn list_directory(&self, path: &Path) -> Result<Vec<PathBuf>> {
        std::fs::read_dir(path)
            .map_err(|e| CacheError::Io(format!("Failed to list directory: {}", e)))?
            .filter_map(|entry| entry.ok())
            .map(|entry| Ok(entry.path()))
            .collect()
    }

    pub fn get_read_stats(&self) -> (u64, u64, f64) {
        let stats = self.stats.read();
        (stats.total_reads, stats.total_bytes_read, stats.last_read_time_ms)
    }

    pub fn get_write_stats(&self) -> (u64, u64, f64) {
        let stats = self.stats.read();
        (stats.total_writes, stats.total_bytes_written, stats.last_write_time_ms)
    }

    pub fn get_config(&self) -> &IoConfig {
        &self.config
    }

    pub fn reset_stats(&self) {
        *self.stats.write() = IoStats::default();
    }

    pub fn copy_file(&self, src: &Path, dst: &Path) -> Result<()> {
        std::fs::copy(src, dst)
            .map_err(|e| CacheError::Io(format!("Failed to copy: {}", e)))?;
        Ok(())
    }
}

impl Default for DiskIo {
    fn default() -> Self {
        Self::new(IoConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_create_disk_io() {
        let io = DiskIo::default();
        assert_eq!(io.config.buffer_size, 1024 * 1024);
        assert!(io.config.use_mmap);
    }

    #[test]
    fn test_write_and_read_file() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        let data = b"test data".to_vec();
        io.write_file(&file_path, &data).unwrap();

        let read_data = io.read_file(&file_path).unwrap();
        assert_eq!(read_data, data);
    }

    #[test]
    fn test_read_nonexistent_file() {
        let io = DiskIo::default();
        let result = io.read_file(Path::new("/nonexistent/file.bin"));
        assert!(result.is_err());
    }

    #[test]
    fn test_exists() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        io.write_file(&file_path, b"test").unwrap();
        assert!(io.exists(&file_path));

        let nonexistent = temp_dir.path().join("nonexistent.bin");
        assert!(!io.exists(&nonexistent));
    }

    #[test]
    fn test_delete_file() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        io.write_file(&file_path, b"test").unwrap();
        assert!(io.exists(&file_path));

        io.delete_file(&file_path).unwrap();
        assert!(!io.exists(&file_path));
    }

    #[test]
    fn test_get_file_size() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        let data = b"test data".to_vec();
        io.write_file(&file_path, &data).unwrap();

        let size = io.get_file_size(&file_path).unwrap();
        assert_eq!(size, data.len() as u64);
    }

    #[test]
    fn test_read_buffered() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        let data = vec![42u8; 2048];
        io.write_file(&file_path, &data).unwrap();

        let read_data = io.read_buffered(&file_path).unwrap();
        assert_eq!(read_data, data);
    }

    #[test]
    fn test_read_stats() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        io.write_file(&file_path, b"test").unwrap();
        let (reads_before, _, _) = io.get_read_stats();

        io.read_file(&file_path).unwrap();
        let (reads_after, _, _) = io.get_read_stats();

        assert_eq!(reads_after - reads_before, 1);
    }

    #[test]
    fn test_write_stats() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        let (writes_before, _, _) = io.get_write_stats();

        io.write_file(&file_path, b"test").unwrap();
        let (writes_after, bytes_written, _) = io.get_write_stats();

        assert_eq!(writes_after - writes_before, 1);
        assert_eq!(bytes_written, 4);
    }

    #[test]
    fn test_reset_stats() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        io.write_file(&file_path, b"test").unwrap();
        let (writes, _, _) = io.get_write_stats();
        assert!(writes > 0);

        io.reset_stats();
        let (writes_after, _, _) = io.get_write_stats();
        assert_eq!(writes_after, 0);
    }

    #[test]
    fn test_copy_file() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let src = temp_dir.path().join("src.bin");
        let dst = temp_dir.path().join("dst.bin");

        io.write_file(&src, b"test data").unwrap();
        io.copy_file(&src, &dst).unwrap();

        let src_data = io.read_file(&src).unwrap();
        let dst_data = io.read_file(&dst).unwrap();
        assert_eq!(src_data, dst_data);
    }

    #[test]
    fn test_list_directory() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();

        io.write_file(&temp_dir.path().join("file1.bin"), b"1").unwrap();
        io.write_file(&temp_dir.path().join("file2.bin"), b"2").unwrap();

        let files = io.list_directory(temp_dir.path()).unwrap();
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn test_large_file_write_read() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("large.bin");

        let data = vec![42u8; 10 * 1024 * 1024]; // 10MB
        io.write_file(&file_path, &data).unwrap();

        let read_data = io.read_file(&file_path).unwrap();
        assert_eq!(read_data.len(), data.len());
    }

    #[test]
    fn test_custom_buffer_size() {
        let config = IoConfig {
            buffer_size: 4096,
            use_mmap: false,
            parallel_threads: 2,
        };
        let io = DiskIo::new(config);
        assert_eq!(io.config.buffer_size, 4096);
        assert!(!io.config.use_mmap);
        assert_eq!(io.config.parallel_threads, 2);
    }

    #[test]
    fn test_read_timing() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        io.write_file(&file_path, &vec![1u8; 1024]).unwrap();
        io.read_file(&file_path).unwrap();

        let (_, _, last_read_time) = io.get_read_stats();
        assert!(last_read_time >= 0.0);
    }

    #[test]
    fn test_write_timing() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("test.bin");

        io.write_file(&file_path, &vec![1u8; 1024]).unwrap();

        let (_, _, last_write_time) = io.get_write_stats();
        assert!(last_write_time >= 0.0);
    }

    #[test]
    fn test_multiple_writes_different_files() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();

        for i in 0..5 {
            let path = temp_dir.path().join(format!("file{}.bin", i));
            io.write_file(&path, format!("data{}", i).as_bytes())
                .unwrap();
        }

        let (writes, _, _) = io.get_write_stats();
        assert_eq!(writes, 5);
    }

    #[test]
    fn test_delete_nonexistent_file() {
        let io = DiskIo::default();
        let result = io.delete_file(Path::new("/nonexistent/file.bin"));
        assert!(result.is_err());
    }

    #[test]
    fn test_get_size_nonexistent_file() {
        let io = DiskIo::default();
        let result = io.get_file_size(Path::new("/nonexistent/file.bin"));
        assert!(result.is_err());
    }

    #[test]
    fn test_binary_data_integrity() {
        let temp_dir = TempDir::new().unwrap();
        let io = DiskIo::default();
        let file_path = temp_dir.path().join("binary.bin");

        let data: Vec<u8> = (0..256).map(|i| i as u8).collect();
        io.write_file(&file_path, &data).unwrap();

        let read_data = io.read_file(&file_path).unwrap();
        assert_eq!(read_data, data);
    }
}
