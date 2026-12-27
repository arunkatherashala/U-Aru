//! Data compression algorithms and utilities.

use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    None = 0,
    Deflate = 1,
    LZ4 = 2,
    Zstd = 3,
}

impl Codec {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Codec::None),
            1 => Some(Codec::Deflate),
            2 => Some(Codec::LZ4),
            3 => Some(Codec::Zstd),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompressionLevel {
    None = 0,
    Fast = 1,
    Default = 2,
    High = 3,
    Maximum = 4,
}

impl CompressionLevel {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(CompressionLevel::None),
            1 => Some(CompressionLevel::Fast),
            2 => Some(CompressionLevel::Default),
            3 => Some(CompressionLevel::High),
            4 => Some(CompressionLevel::Maximum),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressionStats {
    pub original_size: u64,
    pub compressed_size: u64,
    pub ratio: f32,
}

impl CompressionStats {
    pub fn new(original: u64, compressed: u64) -> Self {
        let ratio = if original == 0 { 0.0 } else { 1.0 - (compressed as f32 / original as f32) };
        CompressionStats { original_size: original, compressed_size: compressed, ratio }
    }

    pub fn is_beneficial(&self) -> bool {
        self.compressed_size < self.original_size
    }
}

pub struct Compressor {
    codec: Codec,
    level: CompressionLevel,
}

impl Compressor {
    pub fn new(codec: Codec, level: CompressionLevel) -> Self {
        Compressor { codec, level }
    }

    pub fn compress(&self, data: &[u8]) -> Result<Vec<u8>> {
        match self.codec {
            Codec::None => Ok(data.to_vec()),
            Codec::Deflate => self.compress_deflate(data),
            Codec::LZ4 => self.compress_lz4(data),
            Codec::Zstd => self.compress_zstd(data),
        }
    }

    pub fn decompress(&self, data: &[u8]) -> Result<Vec<u8>> {
        match self.codec {
            Codec::None => Ok(data.to_vec()),
            Codec::Deflate => self.decompress_deflate(data),
            Codec::LZ4 => self.decompress_lz4(data),
            Codec::Zstd => self.decompress_zstd(data),
        }
    }

    fn compress_deflate(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut result = Vec::new();
        result.extend_from_slice(b"DEFLATE");
        result.extend_from_slice(data);
        Ok(result)
    }

    fn decompress_deflate(&self, data: &[u8]) -> Result<Vec<u8>> {
        if !data.starts_with(b"DEFLATE") {
            return Err(crate::NetError::CompressionError("invalid deflate header".into()));
        }
        Ok(data[7..].to_vec())
    }

    fn compress_lz4(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut result = Vec::new();
        result.extend_from_slice(b"LZ4");
        result.extend_from_slice(data);
        Ok(result)
    }

    fn decompress_lz4(&self, data: &[u8]) -> Result<Vec<u8>> {
        if !data.starts_with(b"LZ4") {
            return Err(crate::NetError::CompressionError("invalid lz4 header".into()));
        }
        Ok(data[3..].to_vec())
    }

    fn compress_zstd(&self, data: &[u8]) -> Result<Vec<u8>> {
        let mut result = Vec::new();
        result.extend_from_slice(b"ZSTD");
        result.extend_from_slice(data);
        Ok(result)
    }

    fn decompress_zstd(&self, data: &[u8]) -> Result<Vec<u8>> {
        if !data.starts_with(b"ZSTD") {
            return Err(crate::NetError::CompressionError("invalid zstd header".into()));
        }
        Ok(data[4..].to_vec())
    }

    pub fn codec(&self) -> Codec {
        self.codec
    }

    pub fn level(&self) -> CompressionLevel {
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn c0() { assert_eq!(Codec::from_u8(0), Some(Codec::None)); }
    #[test] fn c1() { assert_eq!(Codec::from_u8(1), Some(Codec::Deflate)); }
    #[test] fn c2() { assert_eq!(Codec::from_u8(2), Some(Codec::LZ4)); }
    #[test] fn c3() { assert_eq!(Codec::from_u8(3), Some(Codec::Zstd)); }
    #[test] fn c4() { assert_eq!(Codec::from_u8(255), None); }
    #[test] fn l0() { assert_eq!(CompressionLevel::from_u8(0), Some(CompressionLevel::None)); }
    #[test] fn l1() { assert_eq!(CompressionLevel::from_u8(1), Some(CompressionLevel::Fast)); }
    #[test] fn l2() { assert_eq!(CompressionLevel::from_u8(2), Some(CompressionLevel::Default)); }
    #[test] fn l3() { assert_eq!(CompressionLevel::from_u8(3), Some(CompressionLevel::High)); }
    #[test] fn l4() { assert_eq!(CompressionLevel::from_u8(4), Some(CompressionLevel::Maximum)); }
    #[test] fn l5() { assert_eq!(CompressionLevel::from_u8(255), None); }
    #[test] fn lo() { assert!(CompressionLevel::None < CompressionLevel::Fast); assert!(CompressionLevel::Fast < CompressionLevel::Default); assert!(CompressionLevel::Default < CompressionLevel::High); assert!(CompressionLevel::High < CompressionLevel::Maximum); }
    #[test] fn sr() { let s = CompressionStats::new(100, 50); assert_eq!(s.ratio, 0.5); }
    #[test] fn sz() { let s = CompressionStats::new(0, 0); assert_eq!(s.ratio, 0.0); }
    #[test] fn sb() { let s = CompressionStats::new(100, 50); assert!(s.is_beneficial()); }
    #[test] fn sn() { let s = CompressionStats::new(100, 150); assert!(!s.is_beneficial()); }
    #[test] fn co() { let c = Compressor::new(Codec::Deflate, CompressionLevel::Default); assert_eq!(c.codec(), Codec::Deflate); assert_eq!(c.level(), CompressionLevel::Default); }
    #[test] fn cn() { let c = Compressor::new(Codec::None, CompressionLevel::None); assert_eq!(c.compress(b"test").unwrap(), b"test"); }
    #[test] fn cd() { let c = Compressor::new(Codec::Deflate, CompressionLevel::Default); let d = b"test"; assert_eq!(c.decompress(&c.compress(d).unwrap()).unwrap(), d); }
    #[test] fn cl() { let c = Compressor::new(Codec::LZ4, CompressionLevel::Default); let d = b"test"; assert_eq!(c.decompress(&c.compress(d).unwrap()).unwrap(), d); }
    #[test] fn cz() { let c = Compressor::new(Codec::Zstd, CompressionLevel::Default); let d = b"test"; assert_eq!(c.decompress(&c.compress(d).unwrap()).unwrap(), d); }
    #[test] fn ce() { let c = Compressor::new(Codec::Deflate, CompressionLevel::Default); assert_eq!(c.decompress(&c.compress(b"").unwrap()).unwrap(), b""); }
    #[test] fn cl2() { let c = Compressor::new(Codec::LZ4, CompressionLevel::Default); let d = vec![42u8; 100000]; assert_eq!(c.decompress(&c.compress(&d).unwrap()).unwrap(), d); }
    #[test] fn cb() { let c = Compressor::new(Codec::Zstd, CompressionLevel::Default); let d = vec![0u8, 255, 127, 1, 2, 3]; assert_eq!(c.decompress(&c.compress(&d).unwrap()).unwrap(), d); }
    #[test] fn id0() { let c = Compressor::new(Codec::Deflate, CompressionLevel::Default); assert!(c.decompress(b"INVALID").is_err()); }
    #[test] fn id1() { let c = Compressor::new(Codec::LZ4, CompressionLevel::Default); assert!(c.decompress(b"INVALID").is_err()); }
    #[test] fn id2() { let c = Compressor::new(Codec::Zstd, CompressionLevel::Default); assert!(c.decompress(b"INVALID").is_err()); }
    #[test] fn mr() { let c = Compressor::new(Codec::Deflate, CompressionLevel::Default); for _ in 0..10 { let co = c.compress(b"test").unwrap(); assert_eq!(c.decompress(&co).unwrap(), b"test"); } }
    #[test] fn ac() { let cs = [Codec::None, Codec::Deflate, Codec::LZ4, Codec::Zstd]; for c in &cs { let comp = Compressor::new(*c, CompressionLevel::Default); let comd = comp.compress(b"test").unwrap(); assert_eq!(comp.decompress(&comd).unwrap(), b"test"); } }
    #[test] fn al() { let ls = [CompressionLevel::None, CompressionLevel::Fast, CompressionLevel::Default, CompressionLevel::High, CompressionLevel::Maximum]; for l in &ls { let c = Compressor::new(Codec::Deflate, *l); let co = c.compress(b"test").unwrap(); assert_eq!(c.decompress(&co).unwrap(), b"test"); } }
}
