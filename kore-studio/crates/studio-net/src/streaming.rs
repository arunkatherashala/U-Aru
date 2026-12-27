//! Data stream pipelines with backpressure handling.

use crate::Result;
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackpressureMode {
    Block,
    DropOldest,
    Error,
}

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
            BackpressureMode::Block => self.buffer.write(data),
            BackpressureMode::DropOldest => {
                if self.buffer.available() + data.len() > self.buffer.capacity() {
                    let excess = self.buffer.available() + data.len() - self.buffer.capacity();
                    let _ = self.buffer.read(excess);
                }
                self.buffer.write(data)
            }
            BackpressureMode::Error => self.buffer.write(data),
        }
    }

    pub fn read(&self, len: usize) -> Result<Vec<u8>> {
        self.buffer.read(len)
    }

    pub fn mode(&self) -> BackpressureMode {
        self.mode
    }
}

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

    #[test] fn sb0() { let b = StreamBuffer::new(1024); assert_eq!(b.capacity(), 1024); assert_eq!(b.available(), 0); assert!(!b.is_closed()); }
    #[test] fn sb1() { let b = StreamBuffer::new(100); assert_eq!(b.write(b"hello").unwrap(), 5); assert_eq!(b.available(), 5); }
    #[test] fn sb2() { let b = StreamBuffer::new(100); b.write(b"a").unwrap(); b.write(b"b").unwrap(); assert_eq!(b.available(), 2); }
    #[test] fn sb3() { let b = StreamBuffer::new(10); assert!(b.write(b"hello world").is_err()); }
    #[test] fn sb4() { let b = StreamBuffer::new(100); b.write(b"h").unwrap(); assert_eq!(b.read(1).unwrap(), b"h"); assert_eq!(b.available(), 0); }
    #[test] fn sb5() { let b = StreamBuffer::new(100); b.write(b"hello").unwrap(); assert_eq!(b.read(2).unwrap(), b"he"); assert_eq!(b.available(), 3); }
    #[test] fn sb6() { let b = StreamBuffer::new(100); assert!(b.read(5).is_err()); }
    #[test] fn sb7() { let b = StreamBuffer::new(100); assert_eq!(b.read(0).unwrap(), b""); }
    #[test] fn sb8() { let b = StreamBuffer::new(100); b.close(); assert!(b.is_closed()); }
    #[test] fn sb9() { let b = StreamBuffer::new(100); b.close(); assert!(b.write(b"h").is_err()); }
    #[test] fn sb10() { let b = StreamBuffer::new(100); assert_eq!(b.bytes_written(), 0); b.write(b"h").unwrap(); assert_eq!(b.bytes_written(), 1); b.read(1).unwrap(); assert_eq!(b.bytes_read(), 1); }
    #[test] fn sb11() { let b = StreamBuffer::new(100); b.write(b"h").unwrap(); assert_eq!(b.available(), 1); b.clear(); assert_eq!(b.available(), 0); }
    #[test] fn sb12() { let b1 = StreamBuffer::new(100); let b2 = b1.clone(); b1.write(b"h").unwrap(); assert_eq!(b2.available(), 1); }
    #[test] fn sb13() { let b = StreamBuffer::new(10000); let d = vec![42u8; 5000]; assert!(b.write(&d).is_ok()); assert_eq!(b.available(), 5000); }
    #[test] fn sb14() { let b = StreamBuffer::new(10); assert!(b.write(&vec![0u8; 10]).is_ok()); }
    #[test] fn sb15() { let b = StreamBuffer::new(10); b.write(&vec![0u8; 5]).unwrap(); assert!(b.write(&vec![0u8; 6]).is_err()); }
    #[test] fn bh0() { let b = StreamBuffer::new(100); let h = BackpressureHandler::new(b, BackpressureMode::Block); assert_eq!(h.mode(), BackpressureMode::Block); }
    #[test] fn bh1() { let b = StreamBuffer::new(10); let h = BackpressureHandler::new(b, BackpressureMode::DropOldest); h.write(b"h").unwrap(); h.write(b"w").unwrap(); }
    #[test] fn bh2() { let b = StreamBuffer::new(10); let h = BackpressureHandler::new(b, BackpressureMode::Error); assert_eq!(h.mode(), BackpressureMode::Error); }
    #[test] fn st0() { let s = Stream::new(1024); assert!(!s.is_paused()); }
    #[test] fn st1() { let s = Stream::new(1024); assert!(s.write(b"h").is_ok()); }
    #[test] fn st2() { let s = Stream::new(1024); s.write(b"h").unwrap(); assert_eq!(s.read(1).unwrap(), b"h"); }
    #[test] fn st3() { let s = Stream::new(1024); s.pause(); assert!(s.is_paused()); assert!(s.write(b"t").is_err()); }
    #[test] fn st4() { let s = Stream::new(1024); s.pause(); s.resume(); assert!(!s.is_paused()); assert!(s.write(b"t").is_ok()); }
    #[test] fn st5() { let s = Stream::new(1024); for _ in 0..5 { s.pause(); assert!(s.is_paused()); s.resume(); assert!(!s.is_paused()); } }
    #[test] fn st6() { let s = Stream::new(1024); s.write(b"a").unwrap(); s.write(b"b").unwrap(); assert_eq!(s.read(1).unwrap(), b"a"); assert_eq!(s.read(1).unwrap(), b"b"); }
    #[test] fn st7() { let s = Stream::new(1000); for i in 0..10 { let d = format!("m{}", i).into_bytes(); s.write(&d).unwrap(); } }
    #[test] fn st8() { let s = Stream::new(1024); let b = s.buffer(); b.write(b"t").unwrap(); assert_eq!(b.available(), 1); }
    #[test] fn st9() { let s1 = Stream::new(1024); let s2 = s1.clone(); s1.write(b"t").unwrap(); assert_eq!(s2.read(1).unwrap(), b"t"); }
    #[test] fn bh3() { let b = StreamBuffer::new(100); let h = BackpressureHandler::new(b, BackpressureMode::Block); h.write(b"h").unwrap(); assert_eq!(h.read(1).unwrap(), b"h"); }
    #[test] fn sb16() { let b = StreamBuffer::new(100); for i in 0..20 { let d = vec![i as u8; 2]; b.write(&d).ok(); b.read(2).ok(); } }
}
