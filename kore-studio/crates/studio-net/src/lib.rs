//! KORE Studio networking: sockets, protocols, compression, and streaming.
//!
//! * [`sockets`] provides low-level socket abstractions for TCP and UDP.
//! * [`protocols`] implements message serialization and frame handling.
//! * [`compression`] offers multiple compression algorithms for bandwidth efficiency.
//! * [`streaming`] manages data stream pipelines with backpressure handling.

pub mod sockets;
pub mod protocols;
pub mod compression;
pub mod streaming;

pub use sockets::{Socket, SocketError, SocketAddr};
pub use protocols::{Message, MessageCodec, Frame};
pub use compression::{Codec, CompressionLevel};
pub use streaming::{Stream, StreamBuffer, BackpressureHandler};

/// Networking errors.
#[derive(Debug, Clone, PartialEq)]
pub enum NetError {
    SocketError(String),
    ProtocolError(String),
    CompressionError(String),
    StreamError(String),
    InvalidData(String),
    Disconnected,
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NetError::SocketError(e) => write!(f, "socket error: {}", e),
            NetError::ProtocolError(e) => write!(f, "protocol error: {}", e),
            NetError::CompressionError(e) => write!(f, "compression error: {}", e),
            NetError::StreamError(e) => write!(f, "stream error: {}", e),
            NetError::InvalidData(e) => write!(f, "invalid data: {}", e),
            NetError::Disconnected => f.write_str("connection disconnected"),
        }
    }
}

impl std::error::Error for NetError {}

pub type Result<T> = std::result::Result<T, NetError>;
