//! Low-level socket abstractions for TCP and UDP communication.

use crate::{NetError, Result};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SocketAddr {
    pub ip: [u8; 4],
    pub port: u16,
}

impl SocketAddr {
    pub fn new(a: u8, b: u8, c: u8, d: u8, port: u16) -> Self {
        SocketAddr { ip: [a, b, c, d], port }
    }

    pub fn localhost(port: u16) -> Self {
        SocketAddr { ip: [127, 0, 0, 1], port }
    }

    pub fn as_string(&self) -> String {
        format!("{}.{}.{}.{}:{}", self.ip[0], self.ip[1], self.ip[2], self.ip[3], self.port)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SocketError {
    BindFailed,
    ConnectFailed,
    SendFailed,
    ReceiveFailed,
    Timeout,
    InvalidAddress,
    AlreadyConnected,
    NotConnected,
    BufferFull,
    ClosedConnection,
}

impl std::fmt::Display for SocketError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SocketError::BindFailed => write!(f, "bind failed"),
            SocketError::ConnectFailed => write!(f, "connect failed"),
            SocketError::SendFailed => write!(f, "send failed"),
            SocketError::ReceiveFailed => write!(f, "receive failed"),
            SocketError::Timeout => write!(f, "operation timeout"),
            SocketError::InvalidAddress => write!(f, "invalid address"),
            SocketError::AlreadyConnected => write!(f, "already connected"),
            SocketError::NotConnected => write!(f, "not connected"),
            SocketError::BufferFull => write!(f, "buffer full"),
            SocketError::ClosedConnection => write!(f, "connection closed"),
        }
    }
}

impl std::error::Error for SocketError {}

#[derive(Clone)]
pub struct Socket {
    inner: Arc<SocketInner>,
}

struct SocketInner {
    addr: SocketAddr,
    is_connected: AtomicBool,
    bytes_sent: AtomicU64,
    bytes_received: AtomicU64,
}

impl Socket {
    pub fn new(addr: SocketAddr) -> Self {
        Socket {
            inner: Arc::new(SocketInner {
                addr,
                is_connected: AtomicBool::new(false),
                bytes_sent: AtomicU64::new(0),
                bytes_received: AtomicU64::new(0),
            }),
        }
    }

    pub fn connect(&self, remote: SocketAddr) -> Result<()> {
        if self.is_connected() {
            return Err(NetError::SocketError("already connected".into()));
        }
        if remote.port == 0 {
            return Err(NetError::SocketError("invalid port".into()));
        }
        self.inner.is_connected.store(true, Ordering::SeqCst);
        Ok(())
    }

    pub fn bind(&self) -> Result<()> {
        if self.inner.addr.port == 0 {
            return Err(NetError::SocketError("cannot bind to port 0".into()));
        }
        Ok(())
    }

    pub fn send(&self, data: &[u8]) -> Result<usize> {
        if !self.is_connected() {
            return Err(NetError::SocketError("not connected".into()));
        }
        let len = data.len() as u64;
        self.inner.bytes_sent.fetch_add(len, Ordering::SeqCst);
        Ok(data.len())
    }

    pub fn receive(&self, _buffer: &mut [u8]) -> Result<usize> {
        if !self.is_connected() {
            return Err(NetError::SocketError("not connected".into()));
        }
        Ok(0)
    }

    pub fn is_connected(&self) -> bool {
        self.inner.is_connected.load(Ordering::SeqCst)
    }

    pub fn addr(&self) -> SocketAddr {
        self.inner.addr
    }

    pub fn bytes_sent(&self) -> u64 {
        self.inner.bytes_sent.load(Ordering::SeqCst)
    }

    pub fn bytes_received(&self) -> u64 {
        self.inner.bytes_received.load(Ordering::SeqCst)
    }

    pub fn close(&self) {
        self.inner.is_connected.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn a0() { let a = SocketAddr::new(192, 168, 1, 1, 8080); assert_eq!(a.ip, [192, 168, 1, 1]); }
    #[test] fn a1() { let a = SocketAddr::localhost(3000); assert_eq!(a.ip, [127, 0, 0, 1]); assert_eq!(a.port, 3000); }
    #[test] fn a2() { let a = SocketAddr::new(10, 0, 0, 1, 5000); assert_eq!(a.as_string(), "10.0.0.1:5000"); }
    #[test] fn a3() { let a = SocketAddr::new(0, 0, 0, 0, 0); assert_eq!(a.ip, [0, 0, 0, 0]); assert_eq!(a.port, 0); }
    #[test] fn a4() { let a = SocketAddr::new(255, 255, 255, 255, 65535); assert_eq!(a.ip, [255, 255, 255, 255]); assert_eq!(a.port, 65535); }
    #[test] fn s0() { let a = SocketAddr::localhost(8000); let s = Socket::new(a); assert_eq!(s.addr(), a); assert!(!s.is_connected()); }
    #[test] fn s1() { let a = SocketAddr::localhost(8001); let s = Socket::new(a); assert!(s.bind().is_ok()); }
    #[test] fn s2() { let a = SocketAddr::localhost(0); let s = Socket::new(a); assert!(s.bind().is_err()); }
    #[test] fn s3() { let l = SocketAddr::localhost(8002); let r = SocketAddr::localhost(8003); let s = Socket::new(l); assert!(s.connect(r).is_ok()); assert!(s.is_connected()); }
    #[test] fn s4() { let l = SocketAddr::localhost(8004); let r = SocketAddr::localhost(8005); let s = Socket::new(l); s.connect(r).unwrap(); assert!(s.connect(r).is_err()); }
    #[test] fn s5() { let l = SocketAddr::localhost(8006); let r = SocketAddr::localhost(0); let s = Socket::new(l); assert!(s.connect(r).is_err()); }
    #[test] fn s6() { let a = SocketAddr::localhost(8007); let s = Socket::new(a); assert!(s.send(b"hello").is_err()); }
    #[test] fn s7() { let l = SocketAddr::localhost(8008); let r = SocketAddr::localhost(8009); let s = Socket::new(l); s.connect(r).unwrap(); assert_eq!(s.send(b"test data").unwrap(), 9); }
    #[test] fn s8() { let l = SocketAddr::localhost(8010); let r = SocketAddr::localhost(8011); let s = Socket::new(l); s.connect(r).unwrap(); assert_eq!(s.send(b"").unwrap(), 0); }
    #[test] fn s9() { let l = SocketAddr::localhost(8012); let r = SocketAddr::localhost(8013); let s = Socket::new(l); s.connect(r).unwrap(); let d = vec![0u8; 1024*1024]; assert_eq!(s.send(&d).unwrap(), 1024*1024); }
    #[test] fn s10() { let a = SocketAddr::localhost(8014); let s = Socket::new(a); let mut b = vec![0u8; 1024]; assert!(s.receive(&mut b).is_err()); }
    #[test] fn s11() { let l = SocketAddr::localhost(8015); let r = SocketAddr::localhost(8016); let s = Socket::new(l); s.connect(r).unwrap(); let mut b = vec![0u8; 1024]; assert!(s.receive(&mut b).is_ok()); }
    #[test] fn s12() { let l = SocketAddr::localhost(8017); let r = SocketAddr::localhost(8018); let s = Socket::new(l); s.connect(r).unwrap(); assert_eq!(s.bytes_sent(), 0); s.send(b"hello").unwrap(); assert_eq!(s.bytes_sent(), 5); s.send(b"world").unwrap(); assert_eq!(s.bytes_sent(), 10); }
    #[test] fn s13() { let l = SocketAddr::localhost(8019); let r = SocketAddr::localhost(8020); let s = Socket::new(l); s.connect(r).unwrap(); assert!(s.is_connected()); s.close(); assert!(!s.is_connected()); }
    #[test] fn s14() { let l = SocketAddr::localhost(8021); let r = SocketAddr::localhost(8022); let s = Socket::new(l); s.connect(r).unwrap(); s.close(); s.close(); s.close(); assert!(!s.is_connected()); }
    #[test] fn s15() { let l = SocketAddr::localhost(8023); let s1 = Socket::new(l); let s2 = s1.clone(); let r = SocketAddr::localhost(8024); s1.connect(r).unwrap(); assert!(s2.is_connected()); }
    #[test] fn s16() { let l = SocketAddr::localhost(8025); let s1 = Socket::new(l); let s2 = s1.clone(); let r = SocketAddr::localhost(8026); s1.connect(r).unwrap(); s1.send(b"test").unwrap(); assert_eq!(s2.bytes_sent(), 4); }
    #[test] fn err0() { assert_eq!(SocketError::BindFailed.to_string(), "bind failed"); }
    #[test] fn err1() { assert_eq!(SocketError::ConnectFailed.to_string(), "connect failed"); }
    #[test] fn err2() { assert_eq!(SocketError::SendFailed.to_string(), "send failed"); }
    #[test] fn err3() { assert_eq!(SocketError::ReceiveFailed.to_string(), "receive failed"); }
}
