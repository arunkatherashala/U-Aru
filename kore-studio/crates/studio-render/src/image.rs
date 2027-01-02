//! 8-bit pictures, PNG files and content hashes.

use crate::{RenderError, Result};
use std::path::Path;

/// Tightly packed RGB, rows from the top.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

impl Image {
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Image {
        Image { width, height, rgb: rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect() }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        let i = (y as usize * self.width as usize + x as usize) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    /// This picture with `amount` (0 to 1) of another one of the same size.
    pub fn mixed(mut self, other: &Image, amount: f32) -> Image {
        let part = (amount.clamp(0.0, 1.0) * 256.0).round() as u32;
        for (a, b) in self.rgb.iter_mut().zip(&other.rgb) {
            *a = ((u32::from(*a) * (256 - part) + u32::from(*b) * part + 128) >> 8) as u8;
        }
        self
    }

    /// Pictures of one size joined as light: all count the same. None of none.
    pub fn joined(pictures: impl IntoIterator<Item = Result<Image>>) -> Result<Option<Image>> {
        let light: Vec<f32> = (0..256)
            .map(|v| v as f32 / 255.0)
            .map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) })
            .collect();
        let mut first: Option<Image> = None;
        let (mut sum, mut count) = (Vec::new(), 0u32);
        for picture in pictures {
            let p = picture?;
            count += 1;
            if first.is_none() {
                first = Some(p);
                continue;
            }
            let first = first.as_ref().expect("it is set");
            if sum.is_empty() {
                sum = first.rgb.iter().map(|v| light[usize::from(*v)]).collect();
            }
            sum.iter_mut().zip(&p.rgb).for_each(|(s, v)| *s += light[usize::from(*v)]);
        }
        if let (Some(p), true) = (&mut first, count > 1) {
            for (to, s) in p.rgb.iter_mut().zip(&sum) {
                let v = s / count as f32;
                let v = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
                *to = (v * 255.0).round() as u8;
            }
        }
        Ok(first)
    }

    /// PNG bytes. No dates or other varying chunks: equal pictures give equal
    /// files.
    pub fn to_png(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, self.width, self.height);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let err = |e: png::EncodingError| RenderError::Image(e.to_string());
        let mut w = e.write_header().map_err(err)?;
        w.write_image_data(&self.rgb).map_err(err)?;
        w.finish().map_err(err)?;
        Ok(out)
    }

    pub fn save_png(&self, path: &Path) -> Result<()> {
        std::fs::write(path, self.to_png()?).map_err(|e| RenderError::Image(format!("{}: {e}", path.display())))
    }

    /// Reads an 8-bit RGB or RGBA PNG.
    pub fn load_png(path: &Path) -> Result<Image> {
        let err = |e: String| RenderError::Image(format!("{}: {e}", path.display()));
        let file = std::fs::File::open(path).map_err(|e| err(e.to_string()))?;
        let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut r = decoder.read_info().map_err(|e| err(e.to_string()))?;
        let size = r.output_buffer_size().ok_or_else(|| err("too large".into()))?;
        let mut data = vec![0; size];
        let info = r.next_frame(&mut data).map_err(|e| err(e.to_string()))?;
        data.truncate(info.buffer_size());
        match info.color_type {
            png::ColorType::Rgb => Ok(Image { width: info.width, height: info.height, rgb: data }),
            png::ColorType::Rgba => Ok(Image::from_rgba(info.width, info.height, &data)),
            other => Err(err(format!("colour type {other:?} is not supported"))),
        }
    }
}

/// SHA-256 as lower-case hex.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
        0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
        0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
        0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
        0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
        0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut message = data.to_vec();
    message.push(0x80);
    message.resize(message.len().next_multiple_of(64), 0);
    if message.len() - data.len() < 9 {
        message.resize(message.len() + 64, 0);
    }
    let end = message.len() - 8;
    message[end..].copy_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    for block in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (w, b) in w.iter_mut().zip(block.chunks_exact(4)) {
            *w = u32::from_be_bytes(b.try_into().expect("4 bytes"));
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            v.rotate_right(1);
            v[4] = v[4].wrapping_add(t1);
            v[0] = t1.wrapping_add(s0).wrapping_add(maj);
        }
        h.iter_mut().zip(v).for_each(|(h, v)| *h = h.wrapping_add(v));
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_standard_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn png_round_trip() {
        let i = Image { width: 3, height: 2, rgb: (0..18).map(|v| v * 13).collect() };
        let path = std::env::temp_dir().join(format!("kore-studio-png-{}.png", std::process::id()));
        i.save_png(&path).unwrap();
        let back = Image::load_png(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(back == i);
        assert_eq!(i.pixel(1, 1), i.rgb[12..15]);
    }
}
