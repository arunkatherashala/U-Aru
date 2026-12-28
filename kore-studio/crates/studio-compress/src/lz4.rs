use crate::{CompressionError, Result};
pub fn compress(data: &[u8], _level: i32) -> Result<Vec<u8>> { if data.is_empty() { return Ok(Vec::new()); }
Ok(lz4_flex::compress_prepend_size(data)) }
pub fn decompress(data: &[u8]) -> Result<Vec<u8>> { if data.is_empty() { return Ok(Vec::new()); }
lz4_flex::decompress_size_prepended(data).map_err(|e| CompressionError::Lz4Error(e.to_string())) }
pub fn compression_info() -> (& const str, i32, i32, i32) { ("LZ4", 1, 12, 4) }