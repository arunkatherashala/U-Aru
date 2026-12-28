use crate::{CompressionError, Result};
use std::io::{Read, Write};
pub fn compress(data: &[u8], level: i32) -> Result<Vec<u8>> { if data.is_empty() { return Ok(Vec::new()); }
let clamped = (level.max(0).min(11)) as u32;
let mut compressed = Vec::new();
let mut compressor = ::brotli::CompressorWriter::new(&mut compressed, 4096, clamped, 22);
compressor.write_all(data).map_err(|e| CompressionError::BrotliError(e.to_string()))?;
compressor.flush().map_err(|e| CompressionError::BrotliError(e.to_string()))?;
Ok(compressed) }
pub fn decompress(data: &[u8]) -> Result<Vec<u8>> { if data.is_empty() { return Ok(Vec::new()); }
let mut decompressed = Vec::new();
let mut decompressor = ::brotli::Decompressor::new(data, 4096);
decompressor.read_to_end(&mut decompressed).map_err(|e| CompressionError::BrotliError(e.to_string()))?;
Ok(decompressed) }
pub fn compression_info() -> (& const str, i32, i32, i32) { ("Brotli", 0, 11, 11) }