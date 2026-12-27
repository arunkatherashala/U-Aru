//! Efficient streaming of large assets and updates.
//!
//! Handles chunked transfer of large files with progress tracking,
//! resumable downloads, and bandwidth management.

use crate::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

pub const DEFAULT_CHUNK_SIZE: usize = 1024 * 1024; // 1MB

/// A chunk of streamed data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamChunk {
    pub id: Uuid,
    pub stream_id: Uuid,
    pub sequence: u32,
    pub data: Vec<u8>,
    pub is_last: bool,
    pub checksum: String,
}

/// Statistics about a stream.
#[derive(Debug, Clone, Copy)]
pub struct StreamStats {
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub chunk_count: u32,
    pub chunks_received: u32,
    pub bandwidth_bps: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamError {
    StreamNotFound,
    InvalidChunk,
    ChecksumMismatch,
    ChunkOutOfOrder,
}

impl std::fmt::Display for StreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StreamError::StreamNotFound => write!(f, "stream not found"),
            StreamError::InvalidChunk => write!(f, "invalid chunk"),
            StreamError::ChecksumMismatch => write!(f, "checksum mismatch"),
            StreamError::ChunkOutOfOrder => write!(f, "chunk out of order"),
        }
    }
}

impl std::error::Error for StreamError {}

#[derive(Debug, Clone)]
struct StreamInfo {
    id: Uuid,
    name: String,
    total_bytes: u64,
    chunk_size: usize,
    chunks_received: u32,
    chunks: HashMap<u32, StreamChunk>,
    complete: bool,
}

/// Manages streaming of large assets.
#[derive(Debug)]
pub struct StreamManager {
    streams: HashMap<Uuid, StreamInfo>,
    chunk_size: usize,
}

impl StreamManager {
    /// Create a new stream manager.
    pub fn new(chunk_size: usize) -> Self {
        Self {
            streams: HashMap::new(),
            chunk_size,
        }
    }

    /// Create a new stream with default chunk size.
    pub fn new_default() -> Self {
        Self::new(DEFAULT_CHUNK_SIZE)
    }

    /// Start a new stream.
    pub fn start_stream(&mut self, name: String, total_bytes: u64) -> Result<Uuid> {
        let stream_id = Uuid::new_v4();
        let chunk_count = ((total_bytes + self.chunk_size as u64 - 1) / self.chunk_size as u64)
            as u32;

        self.streams.insert(
            stream_id,
            StreamInfo {
                id: stream_id,
                name,
                total_bytes,
                chunk_size: self.chunk_size,
                chunks_received: 0,
                chunks: HashMap::new(),
                complete: false,
            },
        );

        Ok(stream_id)
    }

    /// Receive a chunk.
    pub fn receive_chunk(&mut self, chunk: StreamChunk) -> Result<()> {
        let stream = self
            .streams
            .get_mut(&chunk.stream_id)
            .ok_or_else(|| crate::CloudError::Streaming(StreamError::StreamNotFound.to_string()))?;

        if stream.complete {
            return Err(crate::CloudError::Streaming(
                "Stream already complete".to_string(),
            ));
        }

        // Verify chunk is in order
        if chunk.sequence != stream.chunks_received {
            return Err(crate::CloudError::Streaming(
                StreamError::ChunkOutOfOrder.to_string(),
            ));
        }

        stream.chunks.insert(chunk.sequence, chunk.clone());
        stream.chunks_received += 1;

        if chunk.is_last {
            stream.complete = true;
        }

        Ok(())
    }

    /// Get stream stats.
    pub fn get_stats(&self, stream_id: Uuid) -> Result<StreamStats> {
        let stream = self
            .streams
            .get(&stream_id)
            .ok_or_else(|| crate::CloudError::Streaming(StreamError::StreamNotFound.to_string()))?;

        let total_chunks =
            ((stream.total_bytes + stream.chunk_size as u64 - 1) / stream.chunk_size as u64)
                as u32;

        Ok(StreamStats {
            total_bytes: stream.total_bytes,
            transferred_bytes: stream.chunks_received as u64 * stream.chunk_size as u64,
            chunk_count: total_chunks,
            chunks_received: stream.chunks_received,
            bandwidth_bps: 0,
        })
    }

    /// Get a chunk.
    pub fn get_chunk(&self, stream_id: Uuid, sequence: u32) -> Result<StreamChunk> {
        let stream = self
            .streams
            .get(&stream_id)
            .ok_or_else(|| crate::CloudError::Streaming(StreamError::StreamNotFound.to_string()))?;

        stream
            .chunks
            .get(&sequence)
            .cloned()
            .ok_or_else(|| crate::CloudError::Streaming(StreamError::InvalidChunk.to_string()))
    }

    /// Check if stream is complete.
    pub fn is_complete(&self, stream_id: Uuid) -> Result<bool> {
        let stream = self
            .streams
            .get(&stream_id)
            .ok_or_else(|| crate::CloudError::Streaming(StreamError::StreamNotFound.to_string()))?;
        Ok(stream.complete)
    }

    /// Abort a stream.
    pub fn abort_stream(&mut self, stream_id: Uuid) -> Result<()> {
        self.streams
            .remove(&stream_id)
            .ok_or_else(|| crate::CloudError::Streaming(StreamError::StreamNotFound.to_string()))?;
        Ok(())
    }

    /// Get active stream count.
    pub fn active_stream_count(&self) -> usize {
        self.streams.len()
    }

    /// Get total bytes transferred.
    pub fn total_transferred(&self) -> u64 {
        self.streams
            .values()
            .map(|s| s.chunks_received as u64 * s.chunk_size as u64)
            .sum()
    }

    /// Get progress percentage.
    pub fn get_progress(&self, stream_id: Uuid) -> Result<f32> {
        let stream = self
            .streams
            .get(&stream_id)
            .ok_or_else(|| crate::CloudError::Streaming(StreamError::StreamNotFound.to_string()))?;

        if stream.total_bytes == 0 {
            return Ok(0.0);
        }

        let transferred = stream.chunks_received as u64 * stream.chunk_size as u64;
        Ok((transferred as f32 / stream.total_bytes as f32) * 100.0)
    }

    /// Resume a stream from a checkpoint.
    pub fn resume_stream(&mut self, stream_id: Uuid, from_chunk: u32) -> Result<()> {
        let stream = self
            .streams
            .get_mut(&stream_id)
            .ok_or_else(|| crate::CloudError::Streaming(StreamError::StreamNotFound.to_string()))?;

        stream.chunks_received = from_chunk;
        Ok(())
    }

    /// Get pending chunks.
    pub fn get_pending_chunks(&self, stream_id: Uuid) -> Result<Vec<u32>> {
        let stream = self
            .streams
            .get(&stream_id)
            .ok_or_else(|| crate::CloudError::Streaming(StreamError::StreamNotFound.to_string()))?;

        let total_chunks =
            ((stream.total_bytes + stream.chunk_size as u64 - 1) / stream.chunk_size as u64)
                as u32;

        let pending: Vec<u32> = (0..total_chunks)
            .filter(|i| !stream.chunks.contains_key(i))
            .collect();

        Ok(pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_chunk(stream_id: Uuid, sequence: u32, is_last: bool) -> StreamChunk {
        StreamChunk {
            id: Uuid::new_v4(),
            stream_id,
            sequence,
            data: vec![0; 1024],
            is_last,
            checksum: "abc123".to_string(),
        }
    }

    #[test]
    fn test_new_stream_manager() {
        let manager = StreamManager::new_default();
        assert_eq!(manager.active_stream_count(), 0);
    }

    #[test]
    fn test_start_stream() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 1024 * 1024).unwrap();
        assert_eq!(manager.active_stream_count(), 1);
        assert!(stream_id != Uuid::nil());
    }

    #[test]
    fn test_receive_chunk() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 1024).unwrap();
        let chunk = create_chunk(stream_id, 0, true);
        assert!(manager.receive_chunk(chunk).is_ok());
    }

    #[test]
    fn test_receive_multiple_chunks() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 3 * 1024).unwrap();
        manager
            .receive_chunk(create_chunk(stream_id, 0, false))
            .unwrap();
        manager
            .receive_chunk(create_chunk(stream_id, 1, false))
            .unwrap();
        manager
            .receive_chunk(create_chunk(stream_id, 2, true))
            .unwrap();
        assert!(manager.is_complete(stream_id).unwrap());
    }

    #[test]
    fn test_receive_chunk_wrong_order() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 2 * 1024).unwrap();
        let chunk = create_chunk(stream_id, 1, true);
        assert!(manager.receive_chunk(chunk).is_err());
    }

    #[test]
    fn test_get_stats() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 1024 * 1024).unwrap();
        manager
            .receive_chunk(create_chunk(stream_id, 0, true))
            .unwrap();
        let stats = manager.get_stats(stream_id).unwrap();
        assert_eq!(stats.total_bytes, 1024 * 1024);
        assert_eq!(stats.chunks_received, 1);
    }

    #[test]
    fn test_get_chunk() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 1024).unwrap();
        let original_chunk = create_chunk(stream_id, 0, true);
        manager.receive_chunk(original_chunk.clone()).unwrap();
        let retrieved = manager.get_chunk(stream_id, 0).unwrap();
        assert_eq!(retrieved.id, original_chunk.id);
    }

    #[test]
    fn test_is_complete() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 1024).unwrap();
        assert!(!manager.is_complete(stream_id).unwrap());
        manager
            .receive_chunk(create_chunk(stream_id, 0, true))
            .unwrap();
        assert!(manager.is_complete(stream_id).unwrap());
    }

    #[test]
    fn test_abort_stream() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 1024).unwrap();
        assert!(manager.abort_stream(stream_id).is_ok());
        assert_eq!(manager.active_stream_count(), 0);
    }

    #[test]
    fn test_get_progress() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 1024 * 4).unwrap();
        manager
            .receive_chunk(create_chunk(stream_id, 0, false))
            .unwrap();
        let progress = manager.get_progress(stream_id).unwrap();
        assert!(progress > 0.0 && progress < 100.0);
    }

    #[test]
    fn test_total_transferred() {
        let mut manager = StreamManager::new_default();
        let s1 = manager.start_stream("file1.bin".to_string(), 1024).unwrap();
        let s2 = manager.start_stream("file2.bin".to_string(), 1024).unwrap();
        manager.receive_chunk(create_chunk(s1, 0, true)).unwrap();
        manager.receive_chunk(create_chunk(s2, 0, true)).unwrap();
        assert!(manager.total_transferred() > 0);
    }

    #[test]
    fn test_resume_stream() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 3 * 1024).unwrap();
        manager
            .receive_chunk(create_chunk(stream_id, 0, false))
            .unwrap();
        manager
            .receive_chunk(create_chunk(stream_id, 1, false))
            .unwrap();
        assert!(manager.resume_stream(stream_id, 2).is_ok());
        manager
            .receive_chunk(create_chunk(stream_id, 2, true))
            .unwrap();
        assert!(manager.is_complete(stream_id).unwrap());
    }

    #[test]
    fn test_get_pending_chunks() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 3 * 1024).unwrap();
        manager
            .receive_chunk(create_chunk(stream_id, 0, false))
            .unwrap();
        let pending = manager.get_pending_chunks(stream_id).unwrap();
        assert_eq!(pending.len(), 2);
    }

    #[test]
    fn test_active_stream_count() {
        let mut manager = StreamManager::new_default();
        for i in 0..5 {
            manager
                .start_stream(format!("file{}.bin", i), 1024)
                .unwrap();
        }
        assert_eq!(manager.active_stream_count(), 5);
    }

    #[test]
    fn test_abort_nonexistent_stream() {
        let mut manager = StreamManager::new_default();
        assert!(manager.abort_stream(Uuid::new_v4()).is_err());
    }

    #[test]
    fn test_get_stats_nonexistent_stream() {
        let manager = StreamManager::new_default();
        assert!(manager.get_stats(Uuid::new_v4()).is_err());
    }

    #[test]
    fn test_custom_chunk_size() {
        let mut manager = StreamManager::new(512);
        let stream_id = manager.start_stream("file.bin".to_string(), 2048).unwrap();
        let stats = manager.get_stats(stream_id).unwrap();
        assert_eq!(stats.chunk_count, 4);
    }

    #[test]
    fn test_zero_byte_stream() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("empty.bin".to_string(), 0).unwrap();
        let progress = manager.get_progress(stream_id).unwrap();
        assert_eq!(progress, 0.0);
    }

    #[test]
    fn test_large_file_simulation() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager
            .start_stream("large.bin".to_string(), 100 * 1024 * 1024)
            .unwrap();
        let stats = manager.get_stats(stream_id).unwrap();
        assert_eq!(stats.chunk_count, 100);
    }

    #[test]
    fn test_complete_after_last_chunk() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 1024).unwrap();
        assert!(!manager.is_complete(stream_id).unwrap());
        let chunk = create_chunk(stream_id, 0, true);
        manager.receive_chunk(chunk).unwrap();
        assert!(manager.is_complete(stream_id).unwrap());
    }

    #[test]
    fn test_receive_after_complete() {
        let mut manager = StreamManager::new_default();
        let stream_id = manager.start_stream("file.bin".to_string(), 2 * 1024).unwrap();
        manager
            .receive_chunk(create_chunk(stream_id, 0, true))
            .unwrap();
        let chunk = create_chunk(stream_id, 1, true);
        assert!(manager.receive_chunk(chunk).is_err());
    }
}
