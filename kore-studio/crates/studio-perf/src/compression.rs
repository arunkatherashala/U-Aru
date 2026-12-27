//! Compression utilities for KORE Studio.
//!
//! Provides data compression and decompression strategies.

use std::collections::HashMap;

/// A simple run-length encoding compression.
pub struct RunLengthCompression;

impl RunLengthCompression {
    /// Compress data using run-length encoding.
    pub fn compress(data: &[u8]) -> Vec<(u8, u32)> {
        if data.is_empty() {
            return Vec::new();
        }

        let mut result = Vec::new();
        let mut current_byte = data[0];
        let mut count = 1u32;

        for &byte in &data[1..] {
            if byte == current_byte && count < u32::MAX {
                count += 1;
            } else {
                result.push((current_byte, count));
                current_byte = byte;
                count = 1;
            }
        }

        result.push((current_byte, count));
        result
    }

    /// Decompress data from run-length encoding.
    pub fn decompress(data: &[(u8, u32)]) -> Vec<u8> {
        let mut result = Vec::new();
        for &(byte, count) in data {
            result.extend(std::iter::repeat(byte).take(count as usize));
        }
        result
    }

    /// Get the compression ratio.
    pub fn compression_ratio(original_size: usize, compressed_size: usize) -> f64 {
        if original_size == 0 {
            0.0
        } else {
            1.0 - (compressed_size as f64 / original_size as f64)
        }
    }
}

/// Dictionary-based compression.
pub struct DictionaryCompression {
    dictionary: HashMap<Vec<u8>, u16>,
}

impl DictionaryCompression {
    /// Create a new dictionary compressor.
    pub fn new() -> Self {
        Self {
            dictionary: HashMap::new(),
        }
    }

    /// Add an entry to the dictionary.
    pub fn add_entry(&mut self, pattern: Vec<u8>, code: u16) {
        self.dictionary.insert(pattern, code);
    }

    /// Get the code for a pattern.
    pub fn get_code(&self, pattern: &[u8]) -> Option<u16> {
        self.dictionary.get(pattern).copied()
    }

    /// Get the number of entries in the dictionary.
    pub fn entry_count(&self) -> usize {
        self.dictionary.len()
    }

    /// Clear the dictionary.
    pub fn clear(&mut self) {
        self.dictionary.clear();
    }
}

impl Default for DictionaryCompression {
    fn default() -> Self {
        Self::new()
    }
}

/// Delta encoding for compressing numerical data.
pub struct DeltaEncoding;

impl DeltaEncoding {
    /// Encode data using delta encoding.
    pub fn encode(data: &[u32]) -> Vec<u32> {
        if data.is_empty() {
            return Vec::new();
        }

        let mut result = Vec::with_capacity(data.len());
        result.push(data[0]);

        for i in 1..data.len() {
            result.push(data[i].wrapping_sub(data[i - 1]));
        }

        result
    }

    /// Decode data from delta encoding.
    pub fn decode(data: &[u32]) -> Vec<u32> {
        if data.is_empty() {
            return Vec::new();
        }

        let mut result = Vec::with_capacity(data.len());
        result.push(data[0]);

        for i in 1..data.len() {
            result.push(result[i - 1].wrapping_add(data[i]));
        }

        result
    }
}

/// Variable-length integer encoding.
pub struct VarIntEncoding;

impl VarIntEncoding {
    /// Encode a 32-bit integer using variable-length encoding.
    pub fn encode_u32(mut value: u32) -> Vec<u8> {
        let mut result = Vec::new();

        loop {
            let byte = (value & 0x7F) as u8;
            value >>= 7;

            if value == 0 {
                result.push(byte);
                break;
            } else {
                result.push(byte | 0x80);
            }
        }

        result
    }

    /// Decode a 32-bit integer from variable-length encoding.
    pub fn decode_u32(data: &[u8]) -> Option<(u32, usize)> {
        let mut result = 0u32;
        let mut shift = 0;
        let mut bytes_read = 0;

        for &byte in data {
            bytes_read += 1;
            result |= ((byte & 0x7F) as u32) << shift;

            if byte & 0x80 == 0 {
                return Some((result, bytes_read));
            }

            shift += 7;
            if shift > 32 {
                return None;
            }
        }

        None
    }

    /// Encode a slice of integers.
    pub fn encode_slice(data: &[u32]) -> Vec<u8> {
        let mut result = Vec::new();
        for &value in data {
            result.extend(Self::encode_u32(value));
        }
        result
    }

    /// Decode a slice of integers.
    pub fn decode_slice(data: &[u8]) -> Option<Vec<u32>> {
        let mut result = Vec::new();
        let mut pos = 0;

        while pos < data.len() {
            match Self::decode_u32(&data[pos..]) {
                Some((value, bytes)) => {
                    result.push(value);
                    pos += bytes;
                }
                None => return None,
            }
        }

        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rle_compression() {
        let data = vec![1, 1, 1, 2, 2, 3];
        let compressed = RunLengthCompression::compress(&data);
        assert_eq!(compressed.len(), 3);
        assert_eq!(compressed[0], (1, 3));
        assert_eq!(compressed[1], (2, 2));
        assert_eq!(compressed[2], (3, 1));
    }

    #[test]
    fn test_rle_decompression() {
        let compressed = vec![(1, 3), (2, 2), (3, 1)];
        let decompressed = RunLengthCompression::decompress(&compressed);
        assert_eq!(decompressed, vec![1, 1, 1, 2, 2, 3]);
    }

    #[test]
    fn test_rle_empty() {
        let data: Vec<u8> = vec![];
        let compressed = RunLengthCompression::compress(&data);
        assert!(compressed.is_empty());
    }

    #[test]
    fn test_rle_single_byte() {
        let data = vec![42];
        let compressed = RunLengthCompression::compress(&data);
        assert_eq!(compressed.len(), 1);
        assert_eq!(compressed[0], (42, 1));
    }

    #[test]
    fn test_rle_all_same() {
        let data = vec![5, 5, 5, 5, 5];
        let compressed = RunLengthCompression::compress(&data);
        assert_eq!(compressed.len(), 1);
        assert_eq!(compressed[0], (5, 5));
    }

    #[test]
    fn test_rle_compression_ratio() {
        let original = 1000;
        let compressed = 500;
        let ratio = RunLengthCompression::compression_ratio(original, compressed);
        assert!((ratio - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_dictionary_compression_creation() {
        let compressor = DictionaryCompression::new();
        assert_eq!(compressor.entry_count(), 0);
    }

    #[test]
    fn test_dictionary_compression_add() {
        let mut compressor = DictionaryCompression::new();
        compressor.add_entry(vec![1, 2, 3], 100);
        assert_eq!(compressor.entry_count(), 1);
    }

    #[test]
    fn test_dictionary_compression_get() {
        let mut compressor = DictionaryCompression::new();
        compressor.add_entry(vec![1, 2, 3], 100);
        assert_eq!(compressor.get_code(&[1, 2, 3]), Some(100));
        assert_eq!(compressor.get_code(&[4, 5, 6]), None);
    }

    #[test]
    fn test_dictionary_compression_clear() {
        let mut compressor = DictionaryCompression::new();
        compressor.add_entry(vec![1, 2], 100);
        compressor.add_entry(vec![3, 4], 101);
        assert_eq!(compressor.entry_count(), 2);

        compressor.clear();
        assert_eq!(compressor.entry_count(), 0);
    }

    #[test]
    fn test_dictionary_compression_default() {
        let compressor = DictionaryCompression::default();
        assert_eq!(compressor.entry_count(), 0);
    }

    #[test]
    fn test_delta_encoding_encode() {
        let data = vec![10, 20, 15, 30];
        let encoded = DeltaEncoding::encode(&data);
        assert_eq!(encoded[0], 10);
        assert_eq!(encoded[1], 10);
        assert_eq!(encoded[2], u32::MAX - 4); // 15 - 20 wraps around
        assert_eq!(encoded[3], 15); // 30 - 15
    }

    #[test]
    fn test_delta_encoding_decode() {
        let data = vec![10, 10, 15];
        let decoded = DeltaEncoding::decode(&data);
        assert_eq!(decoded, vec![10, 20, 35]);
    }

    #[test]
    fn test_delta_encoding_empty() {
        let data: Vec<u32> = vec![];
        let encoded = DeltaEncoding::encode(&data);
        assert!(encoded.is_empty());
    }

    #[test]
    fn test_delta_encoding_single() {
        let data = vec![42];
        let encoded = DeltaEncoding::encode(&data);
        assert_eq!(encoded, vec![42]);
    }

    #[test]
    fn test_varint_encode_small() {
        let encoded = VarIntEncoding::encode_u32(127);
        assert_eq!(encoded.len(), 1);
        assert_eq!(encoded[0], 127);
    }

    #[test]
    fn test_varint_encode_large() {
        let encoded = VarIntEncoding::encode_u32(128);
        assert!(encoded.len() > 1);
    }

    #[test]
    fn test_varint_encode_zero() {
        let encoded = VarIntEncoding::encode_u32(0);
        assert_eq!(encoded.len(), 1);
        assert_eq!(encoded[0], 0);
    }

    #[test]
    fn test_varint_decode_small() {
        let data = vec![42];
        let result = VarIntEncoding::decode_u32(&data);
        assert_eq!(result, Some((42, 1)));
    }

    #[test]
    fn test_varint_encode_decode() {
        let original = 300;
        let encoded = VarIntEncoding::encode_u32(original);
        let (decoded, bytes) = VarIntEncoding::decode_u32(&encoded).unwrap();
        assert_eq!(decoded, original);
        assert_eq!(bytes, encoded.len());
    }

    #[test]
    fn test_varint_decode_empty() {
        let data: Vec<u8> = vec![];
        let result = VarIntEncoding::decode_u32(&data);
        assert!(result.is_none());
    }

    #[test]
    fn test_varint_encode_slice() {
        let data = vec![1, 2, 3];
        let encoded = VarIntEncoding::encode_slice(&data);
        assert!(!encoded.is_empty());
    }

    #[test]
    fn test_varint_decode_slice() {
        let data = vec![1, 2, 3];
        let encoded = VarIntEncoding::encode_slice(&data);
        let decoded = VarIntEncoding::decode_slice(&encoded).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_varint_decode_slice_empty() {
        let data: Vec<u8> = vec![];
        let decoded = VarIntEncoding::decode_slice(&data).unwrap();
        assert!(decoded.is_empty());
    }
}
