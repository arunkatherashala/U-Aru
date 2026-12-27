use std::path::{Path, PathBuf};
use std::fs::{self, File};
use std::io::{self, Read, Write, Seek, SeekFrom};

/// Cache versioning constants
pub const CACHE_VERSION_CURRENT: u32 = 1;
pub const CACHE_MAGIC: &[u8] = b"SIMCACHE";

/// Supported compression algorithms for cache storage
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionType {
    None,
    Zstd,
    Lz4,
}

impl CompressionType {
    pub fn to_u8(self) -> u8 {
        match self {
            CompressionType::None => 0,
            CompressionType::Zstd => 1,
            CompressionType::Lz4 => 2,
        }
    }

    pub fn from_u8(value: u8) -> io::Result<Self> {
        match value {
            0 => Ok(CompressionType::None),
            1 => Ok(CompressionType::Zstd),
            2 => Ok(CompressionType::Lz4),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unknown compression type: {}", value),
            )),
        }
    }
}

/// Cache metadata stored at the beginning of a cache file
#[derive(Debug, Clone)]
pub struct CacheMetadata {
    pub version: u32,
    pub compression: CompressionType,
    pub frame_count: u32,
    pub frame_size_bytes: u32,
    pub total_frames_allocated: u32,
}

impl CacheMetadata {
    pub fn new(frame_count: u32, frame_size_bytes: u32, compression: CompressionType) -> Self {
        Self {
            version: CACHE_VERSION_CURRENT,
            compression,
            frame_count,
            frame_size_bytes,
            total_frames_allocated: frame_count,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(32);
        bytes.extend_from_slice(CACHE_MAGIC);
        bytes.extend_from_slice(&self.version.to_le_bytes());
        bytes.push(self.compression.to_u8());
        bytes.extend_from_slice(&self.frame_count.to_le_bytes());
        bytes.extend_from_slice(&self.frame_size_bytes.to_le_bytes());
        bytes.extend_from_slice(&self.total_frames_allocated.to_le_bytes());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < 29 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Cache metadata too short",
            ));
        }

        if &bytes[0..8] != CACHE_MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid cache magic number",
            ));
        }

        let version = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let compression = CompressionType::from_u8(bytes[12])?;
        let frame_count = u32::from_le_bytes([bytes[13], bytes[14], bytes[15], bytes[16]]);
        let frame_size_bytes = u32::from_le_bytes([bytes[17], bytes[18], bytes[19], bytes[20]]);
        let total_frames_allocated =
            u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);

        if version != CACHE_VERSION_CURRENT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unsupported cache version: {}", version),
            ));
        }

        Ok(Self {
            version,
            compression,
            frame_count,
            frame_size_bytes,
            total_frames_allocated,
        })
    }
}

/// Manages simulation cache files with allocation, deallocation, and frame access
pub struct CacheManager {
    cache_path: PathBuf,
    metadata: Option<CacheMetadata>,
}

impl CacheManager {
    /// Create a new cache manager for the given path
    pub fn new<P: AsRef<Path>>(path: P) -> Self {
        Self {
            cache_path: path.as_ref().to_path_buf(),
            metadata: None,
        }
    }

    /// Allocate a new cache file with specified parameters
    pub fn allocate_cache(
        &mut self,
        frame_count: u32,
        frame_size_bytes: u32,
        compression: CompressionType,
    ) -> io::Result<()> {
        if frame_count == 0 || frame_size_bytes == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "frame_count and frame_size_bytes must be non-zero",
            ));
        }

        let metadata = CacheMetadata::new(frame_count, frame_size_bytes, compression);
        let header = metadata.to_bytes();

        let mut file = File::create(&self.cache_path)?;
        file.write_all(&header)?;

        // Pre-allocate space for all frames
        let total_size = header.len() as u64 + (frame_count as u64 * frame_size_bytes as u64);
        file.set_len(total_size)?;

        self.metadata = Some(metadata);
        Ok(())
    }

    /// Load cache metadata from file
    pub fn load_cache(&mut self) -> io::Result<CacheMetadata> {
        let mut file = File::open(&self.cache_path)?;
        let mut header = [0u8; 32];
        file.read_exact(&mut header)?;

        let metadata = CacheMetadata::from_bytes(&header)?;
        self.metadata = Some(metadata.clone());
        Ok(metadata)
    }

    /// Get the current cache metadata
    pub fn metadata(&self) -> Option<&CacheMetadata> {
        self.metadata.as_ref()
    }

    /// Deallocate cache by removing the cache file
    pub fn deallocate_cache(&mut self) -> io::Result<()> {
        if self.cache_path.exists() {
            fs::remove_file(&self.cache_path)?;
        }
        self.metadata = None;
        Ok(())
    }

    /// Get the byte offset for a specific frame in the cache file
    pub fn frame_offset(&self, frame_index: u32) -> io::Result<u64> {
        let metadata = self
            .metadata
            .as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Cache not loaded"))?;

        if frame_index >= metadata.frame_count {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Frame index {} out of bounds", frame_index),
            ));
        }

        let header_size = 32u64;
        let frame_offset = header_size + (frame_index as u64 * metadata.frame_size_bytes as u64);
        Ok(frame_offset)
    }

    /// Seek to a specific frame in the cache file
    pub fn seek_to_frame(&self, file: &mut File, frame_index: u32) -> io::Result<u64> {
        let offset = self.frame_offset(frame_index)?;
        file.seek(SeekFrom::Start(offset))
    }

    /// Write frame data to cache file at specified frame index
    pub fn write_frame(&self, frame_index: u32, data: &[u8]) -> io::Result<()> {
        let metadata = self
            .metadata
            .as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Cache not loaded"))?;

        if data.len() as u32 != metadata.frame_size_bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Data size {} does not match frame size {}",
                    data.len(),
                    metadata.frame_size_bytes
                ),
            ));
        }

        let mut file = File::options()
            .write(true)
            .open(&self.cache_path)?;
        self.seek_to_frame(&mut file, frame_index)?;
        file.write_all(data)?;
        Ok(())
    }

    /// Read frame data from cache file
    pub fn read_frame(&self, frame_index: u32) -> io::Result<Vec<u8>> {
        let metadata = self
            .metadata
            .as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Cache not loaded"))?;

        let mut file = File::open(&self.cache_path)?;
        self.seek_to_frame(&mut file, frame_index)?;

        let mut buffer = vec![0u8; metadata.frame_size_bytes as usize];
        file.read_exact(&mut buffer)?;
        Ok(buffer)
    }

    /// Get cache file size
    pub fn cache_size(&self) -> io::Result<u64> {
        let metadata = fs::metadata(&self.cache_path)?;
        Ok(metadata.len())
    }

    /// Check if cache file exists
    pub fn cache_exists(&self) -> bool {
        self.cache_path.exists()
    }

    /// Get cache file path
    pub fn cache_path(&self) -> &Path {
        &self.cache_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn test_cache_path() -> PathBuf {
        let temp_dir = std::env::temp_dir();
        temp_dir.join(format!("test_cache_{}.bin", std::process::id()))
    }

    #[test]
    fn test_cache_metadata_serialization() {
        let metadata = CacheMetadata::new(100, 256, CompressionType::Zstd);
        let bytes = metadata.to_bytes();
        let loaded = CacheMetadata::from_bytes(&bytes).unwrap();

        assert_eq!(metadata.version, loaded.version);
        assert_eq!(metadata.frame_count, loaded.frame_count);
        assert_eq!(metadata.frame_size_bytes, loaded.frame_size_bytes);
        assert_eq!(metadata.compression, loaded.compression);
    }

    #[test]
    fn test_compression_type_roundtrip() {
        let types = vec![
            CompressionType::None,
            CompressionType::Zstd,
            CompressionType::Lz4,
        ];

        for original in types {
            let u8_val = original.to_u8();
            let restored = CompressionType::from_u8(u8_val).unwrap();
            assert_eq!(original, restored);
        }
    }

    #[test]
    fn test_allocate_cache() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(100, 256, CompressionType::None)
            .unwrap();

        assert!(path.exists());
        assert!(manager.metadata().is_some());

        let metadata = manager.metadata().unwrap();
        assert_eq!(metadata.frame_count, 100);
        assert_eq!(metadata.frame_size_bytes, 256);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_deallocate_cache() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(50, 128, CompressionType::None)
            .unwrap();
        assert!(path.exists());

        manager.deallocate_cache().unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn test_load_cache() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(75, 512, CompressionType::Lz4)
            .unwrap();

        let mut manager2 = CacheManager::new(&path);
        let metadata = manager2.load_cache().unwrap();

        assert_eq!(metadata.frame_count, 75);
        assert_eq!(metadata.frame_size_bytes, 512);
        assert_eq!(metadata.compression, CompressionType::Lz4);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_frame_offset_calculation() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(100, 256, CompressionType::None)
            .unwrap();

        let offset0 = manager.frame_offset(0).unwrap();
        let offset1 = manager.frame_offset(1).unwrap();
        let offset2 = manager.frame_offset(2).unwrap();

        assert_eq!(offset0, 32); // Header size
        assert_eq!(offset1, 32 + 256);
        assert_eq!(offset2, 32 + 512);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_frame_offset_out_of_bounds() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(10, 128, CompressionType::None)
            .unwrap();

        let result = manager.frame_offset(10);
        assert!(result.is_err());

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_write_and_read_frame() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(10, 64, CompressionType::None)
            .unwrap();

        let test_data = vec![42u8; 64];
        manager.write_frame(5, &test_data).unwrap();

        let read_data = manager.read_frame(5).unwrap();
        assert_eq!(read_data, test_data);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_write_multiple_frames() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(5, 32, CompressionType::None)
            .unwrap();

        for i in 0..5 {
            let data = vec![i as u8; 32];
            manager.write_frame(i, &data).unwrap();
        }

        for i in 0..5 {
            let data = manager.read_frame(i).unwrap();
            assert_eq!(data, vec![i as u8; 32]);
        }

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_write_frame_wrong_size() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(10, 128, CompressionType::None)
            .unwrap();

        let wrong_data = vec![0u8; 64];
        let result = manager.write_frame(0, &wrong_data);
        assert!(result.is_err());

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_cache_size() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(100, 256, CompressionType::None)
            .unwrap();

        let size = manager.cache_size().unwrap();
        let expected_size = 32 + (100 * 256) as u64;
        assert_eq!(size, expected_size);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_cache_exists() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let manager = CacheManager::new(&path);
        assert!(!manager.cache_exists());

        let mut manager = CacheManager::new(&path);
        manager
            .allocate_cache(10, 64, CompressionType::None)
            .unwrap();
        assert!(manager.cache_exists());

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_allocate_zero_frames() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        let result = manager.allocate_cache(0, 128, CompressionType::None);
        assert!(result.is_err());
    }

    #[test]
    fn test_allocate_zero_frame_size() {
        let path = test_cache_path();
        let _ = fs::remove_file(&path);

        let mut manager = CacheManager::new(&path);
        let result = manager.allocate_cache(100, 0, CompressionType::None);
        assert!(result.is_err());
    }

    #[test]
    fn test_cache_path_getter() {
        let path = test_cache_path();
        let manager = CacheManager::new(&path);
        assert_eq!(manager.cache_path(), path);
    }
}
