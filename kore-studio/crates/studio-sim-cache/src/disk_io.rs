use std::fs::File;
use std::io::{self, Read, Write, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;

/// I/O performance metrics
#[derive(Debug, Clone)]
pub struct IoMetrics {
    pub bytes_read: u64,
    pub bytes_written: u64,
    pub read_operations: u32,
    pub write_operations: u32,
    pub read_time_ms: u64,
    pub write_time_ms: u64,
}

impl IoMetrics {
    pub fn new() -> Self {
        Self {
            bytes_read: 0,
            bytes_written: 0,
            read_operations: 0,
            write_operations: 0,
            read_time_ms: 0,
            write_time_ms: 0,
        }
    }

    pub fn average_read_speed_mbps(&self) -> f64 {
        if self.read_time_ms == 0 {
            0.0
        } else {
            (self.bytes_read as f64 / (1024.0 * 1024.0))
                / (self.read_time_ms as f64 / 1000.0)
        }
    }

    pub fn average_write_speed_mbps(&self) -> f64 {
        if self.write_time_ms == 0 {
            0.0
        } else {
            (self.bytes_written as f64 / (1024.0 * 1024.0))
                / (self.write_time_ms as f64 / 1000.0)
        }
    }
}

impl Default for IoMetrics {
    fn default() -> Self {
        Self::new()
    }
}

/// Buffered file reader for efficient sequential access
pub struct BufferedFileReader {
    file: File,
    buffer: Vec<u8>,
    buffer_pos: usize,
    buffer_len: usize,
    buffer_size: usize,
}

impl BufferedFileReader {
    /// Create a new buffered file reader with default buffer size (64KB)
    pub fn new<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        Self::with_buffer_size(path, 65536)
    }

    /// Create a new buffered file reader with custom buffer size
    pub fn with_buffer_size<P: AsRef<Path>>(path: P, buffer_size: usize) -> io::Result<Self> {
        let file = File::open(path)?;
        Ok(Self {
            file,
            buffer: vec![0u8; buffer_size],
            buffer_pos: 0,
            buffer_len: 0,
            buffer_size,
        })
    }

    /// Read up to `buf.len()` bytes into `buf`
    pub fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut total_read = 0;

        while total_read < buf.len() {
            if self.buffer_pos >= self.buffer_len {
                self.buffer_len = self.file.read(&mut self.buffer)?;
                self.buffer_pos = 0;

                if self.buffer_len == 0 {
                    break;
                }
            }

            let to_copy = std::cmp::min(
                self.buffer_len - self.buffer_pos,
                buf.len() - total_read,
            );
            buf[total_read..total_read + to_copy]
                .copy_from_slice(&self.buffer[self.buffer_pos..self.buffer_pos + to_copy]);

            self.buffer_pos += to_copy;
            total_read += to_copy;
        }

        Ok(total_read)
    }

    /// Seek to a position in the file
    pub fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.buffer_len = 0;
        self.buffer_pos = 0;
        self.file.seek(pos)
    }

    /// Get current position in file
    pub fn position(&mut self) -> io::Result<u64> {
        let file_pos = self.file.stream_position()?;
        // Adjust for unread data in buffer
        let buffered_offset = (self.buffer_len - self.buffer_pos) as u64;
        Ok(file_pos - buffered_offset)
    }
}

/// Buffered file writer for efficient sequential writes
pub struct BufferedFileWriter {
    file: File,
    buffer: Vec<u8>,
    buffer_len: usize,
    buffer_size: usize,
}

impl BufferedFileWriter {
    /// Create a new buffered file writer with default buffer size (64KB)
    pub fn new<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        Self::with_buffer_size(path, 65536)
    }

    /// Create a new buffered file writer with custom buffer size
    pub fn with_buffer_size<P: AsRef<Path>>(path: P, buffer_size: usize) -> io::Result<Self> {
        let file = File::create(path)?;
        Ok(Self {
            file,
            buffer: vec![0u8; buffer_size],
            buffer_len: 0,
            buffer_size,
        })
    }

    /// Write bytes to the buffer, flushing when full
    pub fn write_bytes(&mut self, data: &[u8]) -> io::Result<()> {
        let mut offset = 0;

        while offset < data.len() {
            let to_copy = std::cmp::min(
                self.buffer_size - self.buffer_len,
                data.len() - offset,
            );

            self.buffer[self.buffer_len..self.buffer_len + to_copy]
                .copy_from_slice(&data[offset..offset + to_copy]);

            self.buffer_len += to_copy;
            offset += to_copy;

            if self.buffer_len >= self.buffer_size {
                self.flush_internal()?;
            }
        }

        Ok(())
    }

    /// Flush internal buffer to disk
    fn flush_internal(&mut self) -> io::Result<()> {
        if self.buffer_len > 0 {
            self.file.write_all(&self.buffer[..self.buffer_len])?;
            self.buffer_len = 0;
        }
        Ok(())
    }

    /// Flush all buffered data and sync to disk
    pub fn flush(&mut self) -> io::Result<()> {
        self.flush_internal()?;
        self.file.sync_all()?;
        Ok(())
    }

    /// Seek to position
    pub fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.flush_internal()?;
        self.file.seek(pos)
    }

    /// Get current position (accounting for buffered data)
    pub fn position(&mut self) -> io::Result<u64> {
        self.flush_internal()?;
        self.file.stream_position()
    }
}

impl Drop for BufferedFileWriter {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

/// Fast parallel I/O manager with metrics tracking
pub struct FastIOManager {
    metrics: Arc<Mutex<IoMetrics>>,
}

impl FastIOManager {
    /// Create a new fast I/O manager
    pub fn new() -> Self {
        Self {
            metrics: Arc::new(Mutex::new(IoMetrics::new())),
        }
    }

    /// Read entire file into memory
    pub fn read_file_full<P: AsRef<Path>>(&self, path: P) -> io::Result<Vec<u8>> {
        let mut file = File::open(path)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;

        if let Ok(mut metrics) = self.metrics.lock() {
            metrics.bytes_read += buffer.len() as u64;
            metrics.read_operations += 1;
        }

        Ok(buffer)
    }

    /// Write entire buffer to file
    pub fn write_file_full<P: AsRef<Path>>(&self, path: P, data: &[u8]) -> io::Result<()> {
        let mut file = File::create(path)?;
        file.write_all(data)?;
        file.sync_all()?;

        if let Ok(mut metrics) = self.metrics.lock() {
            metrics.bytes_written += data.len() as u64;
            metrics.write_operations += 1;
        }

        Ok(())
    }

    /// Read a specific region of a file
    pub fn read_region<P: AsRef<Path>>(
        &self,
        path: P,
        offset: u64,
        size: usize,
    ) -> io::Result<Vec<u8>> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(offset))?;

        let mut buffer = vec![0u8; size];
        let bytes_read = file.read(&mut buffer)?;
        buffer.truncate(bytes_read);

        if let Ok(mut metrics) = self.metrics.lock() {
            metrics.bytes_read += bytes_read as u64;
            metrics.read_operations += 1;
        }

        Ok(buffer)
    }

    /// Write a region at a specific offset
    pub fn write_region<P: AsRef<Path>>(
        &self,
        path: P,
        offset: u64,
        data: &[u8],
    ) -> io::Result<()> {
        let mut file = File::options()
            .write(true)
            .open(path)?;
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(data)?;
        file.sync_all()?;

        if let Ok(mut metrics) = self.metrics.lock() {
            metrics.bytes_written += data.len() as u64;
            metrics.write_operations += 1;
        }

        Ok(())
    }

    /// Get current metrics
    pub fn metrics(&self) -> IoMetrics {
        self.metrics.lock().unwrap().clone()
    }

    /// Reset metrics
    pub fn reset_metrics(&self) {
        if let Ok(mut metrics) = self.metrics.lock() {
            *metrics = IoMetrics::new();
        }
    }
}

impl Default for FastIOManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;

    fn test_file_path() -> PathBuf {
        let temp_dir = std::env::temp_dir();
        temp_dir.join(format!("test_io_{}.bin", std::process::id()))
    }

    #[test]
    fn test_io_metrics_creation() {
        let metrics = IoMetrics::new();
        assert_eq!(metrics.bytes_read, 0);
        assert_eq!(metrics.bytes_written, 0);
    }

    #[test]
    fn test_io_metrics_speed_calculation() {
        let mut metrics = IoMetrics::new();
        metrics.bytes_read = 1024 * 1024; // 1 MB
        metrics.read_time_ms = 1000; // 1 second

        let speed = metrics.average_read_speed_mbps();
        assert!((speed - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_buffered_file_writer() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        {
            let mut writer = BufferedFileWriter::new(&path).unwrap();
            writer.write_bytes(b"Hello, World!").unwrap();
            writer.flush().unwrap();
        }

        let content = fs::read(&path).unwrap();
        assert_eq!(content, b"Hello, World!");

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_buffered_file_reader() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        fs::write(&path, b"Test data").unwrap();

        {
            let mut reader = BufferedFileReader::new(&path).unwrap();
            let mut buffer = vec![0u8; 9];
            reader.read_bytes(&mut buffer).unwrap();
            assert_eq!(&buffer, b"Test data");
        }

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_buffered_reader_multiple_reads() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        let test_data = vec![42u8; 1000];
        fs::write(&path, &test_data).unwrap();

        {
            let mut reader = BufferedFileReader::new(&path).unwrap();
            let mut buffer1 = vec![0u8; 500];
            let mut buffer2 = vec![0u8; 500];

            reader.read_bytes(&mut buffer1).unwrap();
            reader.read_bytes(&mut buffer2).unwrap();

            assert_eq!(&buffer1[..], &test_data[..500]);
            assert_eq!(&buffer2[..], &test_data[500..]);
        }

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_buffered_writer_large_data() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        let test_data = vec![42u8; 10000];

        {
            let mut writer = BufferedFileWriter::new(&path).unwrap();
            writer.write_bytes(&test_data).unwrap();
            writer.flush().unwrap();
        }

        let written = fs::read(&path).unwrap();
        assert_eq!(written, test_data);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_fast_io_manager_read_file() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        let test_data = b"Fast I/O test";
        fs::write(&path, test_data).unwrap();

        let manager = FastIOManager::new();
        let read_data = manager.read_file_full(&path).unwrap();
        assert_eq!(&read_data, test_data);

        let metrics = manager.metrics();
        assert_eq!(metrics.bytes_read, test_data.len() as u64);
        assert_eq!(metrics.read_operations, 1);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_fast_io_manager_write_file() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        let test_data = b"Fast write test";
        let manager = FastIOManager::new();
        manager.write_file_full(&path, test_data).unwrap();

        let written = fs::read(&path).unwrap();
        assert_eq!(&written, test_data);

        let metrics = manager.metrics();
        assert_eq!(metrics.bytes_written, test_data.len() as u64);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_fast_io_manager_read_region() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        let test_data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        fs::write(&path, &test_data).unwrap();

        let manager = FastIOManager::new();
        let region = manager.read_region(&path, 2, 3).unwrap();
        assert_eq!(region, vec![3, 4, 5]);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_fast_io_manager_write_region() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        let initial = vec![0u8; 10];
        fs::write(&path, &initial).unwrap();

        let manager = FastIOManager::new();
        manager.write_region(&path, 3, &[7, 8, 9]).unwrap();

        let result = fs::read(&path).unwrap();
        assert_eq!(result[3], 7);
        assert_eq!(result[4], 8);
        assert_eq!(result[5], 9);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_metrics_reset() {
        let manager = FastIOManager::new();
        let _ = manager.read_file_full(__FILE__);

        let metrics = manager.metrics();
        assert!(metrics.bytes_read > 0);

        manager.reset_metrics();
        let metrics = manager.metrics();
        assert_eq!(metrics.bytes_read, 0);
    }

    #[test]
    fn test_buffered_reader_seek() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        fs::write(&path, b"0123456789").unwrap();

        {
            let mut reader = BufferedFileReader::new(&path).unwrap();
            reader.seek(SeekFrom::Start(5)).unwrap();

            let mut buffer = vec![0u8; 2];
            reader.read_bytes(&mut buffer).unwrap();
            assert_eq!(&buffer, b"56");
        }

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_buffered_writer_seek() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        {
            let mut writer = BufferedFileWriter::new(&path).unwrap();
            writer.write_bytes(b"Hello").unwrap();
            writer.seek(SeekFrom::Start(0)).unwrap();
            writer.write_bytes(b"World").unwrap();
            writer.flush().unwrap();
        }

        let content = fs::read(&path).unwrap();
        assert_eq!(content, b"World");

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_fast_io_metrics_default() {
        let metrics = IoMetrics::default();
        assert_eq!(metrics.bytes_read, 0);
    }

    #[test]
    fn test_fast_io_manager_default() {
        let manager = FastIOManager::default();
        let metrics = manager.metrics();
        assert_eq!(metrics.bytes_read, 0);
    }

    #[test]
    fn test_zero_speed_calculation() {
        let metrics = IoMetrics::new();
        assert_eq!(metrics.average_read_speed_mbps(), 0.0);
    }

    #[test]
    fn test_buffered_reader_position() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        fs::write(&path, b"0123456789").unwrap();

        {
            let mut reader = BufferedFileReader::new(&path).unwrap();
            reader.read_bytes(&mut vec![0u8; 5]).unwrap();
            let pos = reader.position().unwrap();
            assert_eq!(pos, 5);
        }

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_buffered_writer_position() {
        let path = test_file_path();
        let _ = fs::remove_file(&path);

        {
            let mut writer = BufferedFileWriter::new(&path).unwrap();
            writer.write_bytes(b"Test").unwrap();
            writer.flush().unwrap();
            let pos = writer.position().unwrap();
            assert_eq!(pos, 4);
        }

        fs::remove_file(&path).unwrap();
    }
}
