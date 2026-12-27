//! Data stream pipelines with backpressure handling.

use crate::Result;
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// A streaming buffer for buffering data.
#[derive(Clone)]
pub struct StreamBuffer {
    inner: Arc<StreamBufferInner>,
}

struct StreamBufferInner {
    buffer: Mutex<Vec<u8>>,
    capacity: usize,
    bytes_written: AtomicU64,
    bytes_read: AtomicU64,
    is_closed: AtomicBool,
}

impl StreamBuffer {
    pub fn new(capacity: usize) -> Self {
        StreamBuffer {
            inner: Arc::new(StreamBufferInner {
                buffer: Mutex::new(Vec::with_capacity(capacity)),
                capacity,
                bytes_written: AtomicU64::new(0),
                bytes_read: AtomicU64::new(0),
                is_closed: AtomicBool::new(false),
            }),
        }
    }

    pub fn write(&self, data: &[u8]) -> Result<usize> {
        if self.is_closed() {
            return Err(crate::NetError::StreamError("buffer is closed".into()));
        }

        let mut buf = self.inner.buffer.lock();
        if buf.len() + data.len() > self.inner.capacity {
            return Err(crate::NetError::StreamError("buffer full".into()));
        }

        buf.extend_from_slice(data);
        let len = data.len() as u64;
        self.inner.bytes_written.fetch_add(len, Ordering::SeqCst);
        Ok(data.len())
    }

    pub fn read(&self, len: usize) -> Result<Vec<u8>> {
        if len == 0 {
            return Ok(Vec::new());
        }

        let mut buf = self.inner.buffer.lock();
        if buf.is_empty() {
            return Err(crate::NetError::StreamError("no data available".into()));
        }

        let to_read = std::cmp::min(len, buf.len());
        let data = buf.drain(0..to_read).collect::<Vec<_>>();
        let read_len = data.len() as u64;
        self.inner.bytes_read.fetch_add(read_len, Ordering::SeqCst);
        Ok(data)
    }

    pub fn available(&self) -> usize {
        self.inner.buffer.lock().len()
    }

    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }

    pub fn close(&self) {
        self.inner.is_closed.store(true, Ordering::SeqCst);
    }

    pub fn is_closed(&self) -> bool {
        self.inner.is_closed.load(Ordering::SeqCst)
    }

    pub fn bytes_written(&self) -> u64 {
        self.inner.bytes_written.load(Ordering::SeqCst)
    }

    pub fn bytes_read(&self) -> u64 {
        self.inner.bytes_read.load(Ordering::SeqCst)
    }

    pub fn clear(&self) {
        self.inner.buffer.lock().clear();
    }
}

/// Backpressure handling mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackpressureMode {
    /// Block when buffer is full
    Block,
    /// Drop oldest data when buffer is full
    DropOldest,
    /// Return error when buffer is full
    Error,
}

/// Backpressure handler for stream control.
#[derive(Clone)]
pub struct BackpressureHandler {
    buffer: StreamBuffer,
    mode: BackpressureMode,
}

impl BackpressureHandler {
    pub fn new(buffer: StreamBuffer, mode: BackpressureMode) -> Self {
        BackpressureHandler { buffer, mode }
    }

    pub fn write(&self, data: &[u8]) -> Result<usize> {
        match self.mode {
            BackpressureMode::Block => {
                self.buffer.write(data)
            }
            BackpressureMode::DropOldest => {
                if self.buffer.available() + data.len() > self.buffer.capacity() {
                    // Drop some old data
                    let excess = self.buffer.available() + data.len() - self.buffer.capacity();
                    let _ = self.buffer.read(excess);
                }
                self.buffer.write(data)
            }
            BackpressureMode::Error => {
                self.buffer.write(data)
            }
        }
    }

    pub fn read(&self, len: usize) -> Result<Vec<u8>> {
        self.buffer.read(len)
    }

    pub fn mode(&self) -> BackpressureMode {
        self.mode
    }
}

/// A data stream with pipeline capabilities.
#[derive(Clone)]
pub struct Stream {
    buffer: StreamBuffer,
    is_paused: Arc<AtomicBool>,
}

impl Stream {
    pub fn new(capacity: usize) -> Self {
        Stream {
            buffer: StreamBuffer::new(capacity),
            is_paused: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn write(&self, data: &[u8]) -> Result<usize> {
        if self.is_paused.load(Ordering::SeqCst) {
            return Err(crate::NetError::StreamError("stream is paused".into()));
        }
        self.buffer.write(data)
    }

    pub fn read(&self, len: usize) -> Result<Vec<u8>> {
        self.buffer.read(len)
    }

    pub fn pause(&self) {
        self.is_paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.is_paused.store(false, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused.load(Ordering::SeqCst)
    }

    pub fn buffer(&self) -> &StreamBuffer {
        &self.buffer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_buffer_new() {
        let buf = StreamBuffer::new(1024);
        assert_eq!(buf.capacity(), 1024);
        assert_eq!(buf.available(), 0);
        assert!(!buf.is_closed());
    }

    #[test]
    fn stream_buffer_write() {
        let buf = StreamBuffer::new(100);
        let result = buf.write(b"hello");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 5);
        assert_eq!(buf.available(), 5);
    }

    #[test]
    fn stream_buffer_write_multiple() {
        let buf = StreamBuffer::new(100);
        buf.write(b"hello").unwrap();
        buf.write(b"world").unwrap();
        assert_eq!(buf.available(), 10);
    }

    #[test]
    fn stream_buffer_write_full() {
        let buf = StreamBuffer::new(10);
        assert!(buf.write(b"hello world").is_err());
    }

    #[test]
    fn stream_buffer_read() {
        let buf = StreamBuffer::new(100);
        buf.write(b"hello").unwrap();
        let data = buf.read(5).unwrap();
        assert_eq!(data, b"hello");
        assert_eq!(buf.available(), 0);
    }

    #[test]
    fn stream_buffer_read_partial() {
        let buf = StreamBuffer::new(100);
        buf.write(b"hello").unwrap();
        let data = buf.read(2).unwrap();
        assert_eq!(data, b"he");
        assert_eq!(buf.available(), 3);
    }

    #[test]
    fn stream_buffer_read_empty() {
        let buf = StreamBuffer::new(100);
        let result = buf.read(5);
        assert!(result.is_err());
    }

    #[test]
    fn stream_buffer_read_zero() {
        let buf = StreamBuffer::new(100);
        let data = buf.read(0).unwrap();
        assert!(data.is_empty());
    }

    #[test]
    fn stream_buffer_close() {
        let buf = StreamBuffer::new(100);
        buf.close();
        assert!(buf.is_closed());
    }

    #[test]
    fn stream_buffer_write_after_close() {
        let buf = StreamBuffer::new(100);
        buf.close();
        let result = buf.write(b"hello");
        assert!(result.is_err());
    }

    #[test]
    fn stream_buffer_bytes_tracking() {
        let buf = StreamBuffer::new(100);
        assert_eq!(buf.bytes_written(), 0);
        assert_eq!(buf.bytes_read(), 0);

        buf.write(b"hello").unwrap();
        assert_eq!(buf.bytes_written(), 5);

        buf.read(5).unwrap();
        assert_eq!(buf.bytes_read(), 5);
    }

    #[test]
    fn stream_buffer_clear() {
        let buf = StreamBuffer::new(100);
        buf.write(b"hello").unwrap();
        assert_eq!(buf.available(), 5);

        buf.clear();
        assert_eq!(buf.available(), 0);
    }

    #[test]
    fn stream_buffer_clone() {
        let buf1 = StreamBuffer::new(100);
        let buf2 = buf1.clone();

        buf1.write(b"hello").unwrap();
        assert_eq!(buf2.available(), 5);
    }

    #[test]
    fn stream_buffer_large_write() {
        let buf = StreamBuffer::new(10000);
        let data = vec![42u8; 5000];
        let result = buf.write(&data);
        assert!(result.is_ok());
        assert_eq!(buf.available(), 5000);
    }

    #[test]
    fn stream_buffer_exact_capacity() {
        let buf = StreamBuffer::new(10);
        let result = buf.write(&vec![0u8; 10]);
        assert!(result.is_ok());
        assert_eq!(buf.available(), 10);
    }

    #[test]
    fn stream_buffer_exceed_capacity() {
        let buf = StreamBuffer::new(10);
        buf.write(&vec![0u8; 5]).unwrap();
        let result = buf.write(&vec![0u8; 6]);
        assert!(result.is_err());
    }

    #[test]
    fn backpressure_handler_block_mode() {
        let buf = StreamBuffer::new(100);
        let handler = BackpressureHandler::new(buf, BackpressureMode::Block);
        assert_eq!(handler.mode(), BackpressureMode::Block);

        let result = handler.write(b"test");
        assert!(result.is_ok());
    }

    #[test]
    fn backpressure_handler_drop_oldest_mode() {
        let buf = StreamBuffer::new(10);
        let handler = BackpressureHandler::new(buf, BackpressureMode::DropOldest);

        handler.write(b"hello").unwrap();
        handler.write(b"world").unwrap(); // This should drop "hello"

        let available = handler.buffer.available();
        assert!(available <= 5);
    }

    #[test]
    fn backpressure_handler_error_mode() {
        let buf = StreamBuffer::new(10);
        let handler = BackpressureHandler::new(buf, BackpressureMode::Error);
        assert_eq!(handler.mode(), BackpressureMode::Error);

        handler.write(b"hello").unwrap();
        let result = handler.write(b"world world");
        assert!(result.is_err());
    }

    #[test]
    fn stream_creation() {
        let stream = Stream::new(1024);
        assert!(!stream.is_paused());
    }

    #[test]
    fn stream_write() {
        let stream = Stream::new(1024);
        let result = stream.write(b"hello");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 5);
    }

    #[test]
    fn stream_read() {
        let stream = Stream::new(1024);
        stream.write(b"hello").unwrap();
        let data = stream.read(5).unwrap();
        assert_eq!(data, b"hello");
    }

    #[test]
    fn stream_pause() {
        let stream = Stream::new(1024);
        stream.pause();
        assert!(stream.is_paused());

        let result = stream.write(b"test");
        assert!(result.is_err());
    }

    #[test]
    fn stream_resume() {
        let stream = Stream::new(1024);
        stream.pause();
        assert!(stream.is_paused());

        stream.resume();
        assert!(!stream.is_paused());

        let result = stream.write(b"test");
        assert!(result.is_ok());
    }

    #[test]
    fn stream_pause_resume_cycle() {
        let stream = Stream::new(1024);

        for _ in 0..5 {
            stream.pause();
            assert!(stream.is_paused());
            stream.resume();
            assert!(!stream.is_paused());
        }
    }

    #[test]
    fn stream_write_read_cycle() {
        let stream = Stream::new(1024);

        stream.write(b"data1").unwrap();
        stream.write(b"data2").unwrap();

        let d1 = stream.read(5).unwrap();
        let d2 = stream.read(5).unwrap();

        assert_eq!(d1, b"data1");
        assert_eq!(d2, b"data2");
    }

    #[test]
    fn stream_multiple_operations() {
        let stream = Stream::new(1000);

        for i in 0..10 {
            let data = format!("message {}", i).into_bytes();
            stream.write(&data).unwrap();
        }

        for i in 0..10 {
            let len = format!("message {}", i).len();
            let data = stream.read(len).unwrap();
            assert_eq!(data, format!("message {}", i).into_bytes());
        }
    }

    #[test]
    fn stream_buffer_access() {
        let stream = Stream::new(1024);
        let buf = stream.buffer();
        buf.write(b"test").unwrap();
        assert_eq!(buf.available(), 4);
    }

    #[test]
    fn stream_clone() {
        let stream1 = Stream::new(1024);
        let stream2 = stream1.clone();

        stream1.write(b"test").unwrap();

        let data = stream2.read(4).unwrap();
        assert_eq!(data, b"test");
    }

    #[test]
    fn backpressure_handler_read() {
        let buf = StreamBuffer::new(100);
        let handler = BackpressureHandler::new(buf, BackpressureMode::Block);

        handler.write(b"hello").unwrap();
        let data = handler.read(5).unwrap();
        assert_eq!(data, b"hello");
    }

    #[test]
    fn stream_buffer_sequential_operations() {
        let buf = StreamBuffer::new(100);

        for i in 0..20 {
            let data = vec![i as u8; 2];
            let result = buf.write(&data);
            if result.is_ok() {
                buf.read(2).ok();
            }
        }

        assert_eq!(buf.available(), 0);
    }
}
