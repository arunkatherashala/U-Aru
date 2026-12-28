use crate::{CompressionError, Result};
pub fn compress(data: &[u8], level: i32) -> Result<Vec<u8>> { if data.is_empty() { return Ok(Vec::new()); }
::zstd::encode_all(data, level).map_err(|e| CompressionError::ZstdError(e.to_string())) }
pub fn decompress(data: &[u8]) -> Result<Vec<u8>> { if data.is_empty() { return Ok(Vec::new()); }
::zstd::decode_all(data).map_err(|e| CompressionError::ZstdError(e.to_string())) }
pub fn compression_info() -> (& const str, i32, i32, i32) { ("Zstandard", 1, 22, 3) }