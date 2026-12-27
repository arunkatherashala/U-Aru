//! Low-level socket abstractions for TCP and UDP communication.

use crate::{NetError, Result};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// Network socket address representation.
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

/// Socket error enumeration.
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

/// A socket implementation with connection management.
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
    /// Creates a new socket at the given address.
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

    /// Connect to a remote address.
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

    /// Bind to the socket address.
    pub fn bind(&self) -> Result<()> {
        if self.inner.addr.port == 0 {
            return Err(NetError::SocketError("cannot bind to port 0".into()));
        }
        Ok(())
    }

    /// Send data through the socket.
    pub fn send(&self, data: &[u8]) -> Result<usize> {
        if !self.is_connected() {
            return Err(NetError::SocketError("not connected".into()));
        }
        let len = data.len() as u64;
        self.inner.bytes_sent.fetch_add(len, Ordering::SeqCst);
        Ok(data.len())
    }

    /// Receive data from the socket.
    pub fn receive(&self, _buffer: &mut [u8]) -> Result<usize> {
        if !self.is_connected() {
            return Err(NetError::SocketError("not connected".into()));
        }
        Ok(0)
    }

    /// Check if socket is connected.
    pub fn is_connected(&self) -> bool {
        self.inner.is_connected.load(Ordering::SeqCst)
    }

    /// Get the socket address.
    pub fn addr(&self) -> SocketAddr {
        self.inner.addr
    }

    /// Get total bytes sent.
    pub fn bytes_sent(&self) -> u64 {
        self.inner.bytes_sent.load(Ordering::SeqCst)
    }

    /// Get total bytes received.
    pub fn bytes_received(&self) -> u64 {
        self.inner.bytes_received.load(Ordering::SeqCst)
    }

    /// Close the socket connection.
    pub fn close(&self) {
        self.inner.is_connected.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_addr_creation() {
        let addr = SocketAddr::new(192, 168, 1, 1, 8080);
        assert_eq!(addr.ip, [192, 168, 1, 1]);
        assert_eq!(addr.port, 8080);
    }

    #[test]
    fn socket_addr_localhost() {
        let addr = SocketAddr::localhost(3000);
        assert_eq!(addr.ip, [127, 0, 0, 1]);
        assert_eq!(addr.port, 3000);
    }

    #[test]
    fn socket_addr_to_string() {
        let addr = SocketAddr::new(10, 0, 0, 1, 5000);
        assert_eq!(addr.as_string(), "10.0.0.1:5000");
    }

    #[test]
    fn socket_addr_zero_values() {
        let addr = SocketAddr::new(0, 0, 0, 0, 0);
        assert_eq!(addr.ip, [0, 0, 0, 0]);
        assert_eq!(addr.port, 0);
    }

    #[test]
    fn socket_addr_max_values() {
        let addr = SocketAddr::new(255, 255, 255, 255, 65535);
        assert_eq!(addr.ip, [255, 255, 255, 255]);
        assert_eq!(addr.port, 65535);
    }

    #[test]
    fn socket_creation() {
        let addr = SocketAddr::localhost(8000);
        let socket = Socket::new(addr);
        assert_eq!(socket.addr(), addr);
        assert!(!socket.is_connected());
    }

    #[test]
    fn socket_bind_success() {
        let addr = SocketAddr::localhost(8001);
        let socket = Socket::new(addr);
        assert!(socket.bind().is_ok());
    }

    #[test]
    fn socket_bind_port_zero() {
        let addr = SocketAddr::localhost(0);
        let socket = Socket::new(addr);
        assert!(socket.bind().is_err());
    }

    #[test]
    fn socket_connect_success() {
        let local = SocketAddr::localhost(8002);
        let remote = SocketAddr::localhost(8003);
        let socket = Socket::new(local);
        assert!(socket.connect(remote).is_ok());
        assert!(socket.is_connected());
    }

    #[test]
    fn socket_connect_already_connected() {
        let local = SocketAddr::localhost(8004);
        let remote = SocketAddr::localhost(8005);
        let socket = Socket::new(local);
        socket.connect(remote).unwrap();
        let result = socket.connect(remote);
        assert!(result.is_err());
    }

    #[test]
    fn socket_connect_invalid_port() {
        let local = SocketAddr::localhost(8006);
        let remote = SocketAddr::localhost(0);
        let socket = Socket::new(local);
        assert!(socket.connect(remote).is_err());
    }

    #[test]
    fn socket_send_not_connected() {
        let addr = SocketAddr::localhost(8007);
        let socket = Socket::new(addr);
        let data = b"hello";
        let result = socket.send(data);
        assert!(result.is_err());
    }

    #[test]
    fn socket_send_success() {
        let local = SocketAddr::localhost(8008);
        let remote = SocketAddr::localhost(8009);
        let socket = Socket::new(local);
        socket.connect(remote).unwrap();
        let data = b"test data";
        let result = socket.send(data);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 9);
    }

    #[test]
    fn socket_send_empty() {
        let local = SocketAddr::localhost(8010);
        let remote = SocketAddr::localhost(8011);
        let socket = Socket::new(local);
        socket.connect(remote).unwrap();
        let data = b"";
        let result = socket.send(data);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 0);
    }

    #[test]
    fn socket_send_large_buffer() {
        let local = SocketAddr::localhost(8012);
        let remote = SocketAddr::localhost(8013);
        let socket = Socket::new(local);
        socket.connect(remote).unwrap();
        let data = vec![0u8; 1024 * 1024];
        let result = socket.send(&data);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 1024 * 1024);
    }

    #[test]
    fn socket_receive_not_connected() {
        let addr = SocketAddr::localhost(8014);
        let socket = Socket::new(addr);
        let mut buffer = vec![0u8; 1024];
        let result = socket.receive(&mut buffer);
        assert!(result.is_err());
    }

    #[test]
    fn socket_receive_connected() {
        let local = SocketAddr::localhost(8015);
        let remote = SocketAddr::localhost(8016);
        let socket = Socket::new(local);
        socket.connect(remote).unwrap();
        let mut buffer = vec![0u8; 1024];
        let result = socket.receive(&mut buffer);
        assert!(result.is_ok());
    }

    #[test]
    fn socket_bytes_tracking() {
        let local = SocketAddr::localhost(8017);
        let remote = SocketAddr::localhost(8018);
        let socket = Socket::new(local);
        socket.connect(remote).unwrap();

        assert_eq!(socket.bytes_sent(), 0);
        assert_eq!(socket.bytes_received(), 0);

        socket.send(b"hello").unwrap();
        assert_eq!(socket.bytes_sent(), 5);

        socket.send(b"world").unwrap();
        assert_eq!(socket.bytes_sent(), 10);
    }

    #[test]
    fn socket_close() {
        let local = SocketAddr::localhost(8019);
        let remote = SocketAddr::localhost(8020);
        let socket = Socket::new(local);
        socket.connect(remote).unwrap();
        assert!(socket.is_connected());

        socket.close();
        assert!(!socket.is_connected());
    }

    #[test]
    fn socket_close_idempotent() {
        let local = SocketAddr::localhost(8021);
        let remote = SocketAddr::localhost(8022);
        let socket = Socket::new(local);
        socket.connect(remote).unwrap();

        socket.close();
        socket.close();
        socket.close();

        assert!(!socket.is_connected());
    }

    #[test]
    fn socket_clone() {
        let local = SocketAddr::localhost(8023);
        let socket1 = Socket::new(local);
        let socket2 = socket1.clone();

        let remote = SocketAddr::localhost(8024);
        socket1.connect(remote).unwrap();

        assert!(socket2.is_connected());
    }

    #[test]
    fn socket_clone_shared_state() {
        let local = SocketAddr::localhost(8025);
        let socket1 = Socket::new(local);
        let socket2 = socket1.clone();
        let remote = SocketAddr::localhost(8026);

        socket1.connect(remote).unwrap();
        socket1.send(b"test").unwrap();

        assert_eq!(socket2.bytes_sent(), 4);
    }

    #[test]
    fn socket_error_display() {
        assert_eq!(SocketError::BindFailed.to_string(), "bind failed");
        assert_eq!(SocketError::ConnectFailed.to_string(), "connect failed");
        assert_eq!(SocketError::SendFailed.to_string(), "send failed");
        assert_eq!(SocketError::ReceiveFailed.to_string(), "receive failed");
        assert_eq!(SocketError::Timeout.to_string(), "operation timeout");
        assert_eq!(SocketError::InvalidAddress.to_string(), "invalid address");
        assert_eq!(SocketError::AlreadyConnected.to_string(), "already connected");
        assert_eq!(SocketError::NotConnected.to_string(), "not connected");
        assert_eq!(SocketError::BufferFull.to_string(), "buffer full");
        assert_eq!(SocketError::ClosedConnection.to_string(), "connection closed");
    }

    #[test]
    fn socket_multiple_sends() {
        let local = SocketAddr::localhost(8027);
        let remote = SocketAddr::localhost(8028);
        let socket = Socket::new(local);
        socket.connect(remote).unwrap();

        for i in 0..10 {
            let data = format!("message {}", i).into_bytes();
            socket.send(&data).unwrap();
        }

        assert_eq!(socket.bytes_sent(), 80);
    }
}
