//! Motion-JPEG video in an AVI file, written in Rust with no external tools.
//!
//! Every frame is a complete JPEG, which common players and editors read. The
//! files are large compared with H.264; MP4 export is a later package (P4).

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use studio_render::Image;

/// AVI 1.0 stores sizes in 32 bits and many readers stop at 2 GiB.
const MAX_BYTES: u64 = (1 << 31) - 1;
const HAS_INDEX: u32 = 0x10;
const KEY_FRAME: u32 = 0x10;

#[derive(Debug)]
pub enum AviError {
    Io(std::io::Error),
    Jpeg(String),
    /// A frame has another size than the first one, or no usable size.
    FrameSize(u32, u32),
    TooLarge,
    NoFrames,
}

impl std::fmt::Display for AviError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AviError::Io(e) => write!(f, "video file: {e}"),
            AviError::Jpeg(e) => write!(f, "video frame: {e}"),
            AviError::FrameSize(w, h) => write!(f, "video frame of size {w}x{h} does not fit"),
            AviError::TooLarge => f.write_str("the video would pass 2 GiB; render it in parts"),
            AviError::NoFrames => f.write_str("a video needs at least one frame"),
        }
    }
}

impl std::error::Error for AviError {}

impl From<std::io::Error> for AviError {
    fn from(e: std::io::Error) -> Self {
        AviError::Io(e)
    }
}

pub struct AviWriter<W: Write + Seek> {
    out: W,
    size: (u32, u32),
    fps: u32,
    quality: u8,
    /// Offset (from the `movi` tag) and length of each frame.
    index: Vec<(u32, u32)>,
    movi_start: u64,
    position: u64,
}

impl AviWriter<BufWriter<File>> {
    pub fn create(path: &Path, size: (u32, u32), fps: u32, quality: u8) -> Result<Self, AviError> {
        AviWriter::new(BufWriter::new(File::create(path)?), size, fps, quality)
    }
}

impl<W: Write + Seek> AviWriter<W> {
    /// `quality` is the JPEG quality, 1 to 100.
    pub fn new(out: W, size: (u32, u32), fps: u32, quality: u8) -> Result<Self, AviError> {
        // JPEG stores sizes in 16 bits.
        if size.0 == 0 || size.1 == 0 || size.0 > 65535 || size.1 > 65535 {
            return Err(AviError::FrameSize(size.0, size.1));
        }
        let mut w = AviWriter {
            out,
            size,
            fps: fps.max(1),
            quality: quality.clamp(1, 100),
            index: Vec::new(),
            movi_start: 0,
            position: 0,
        };
        // Sizes are filled in by `finish`.
        let header = w.header(0, 0, 0);
        w.out.write_all(&header)?;
        w.position = header.len() as u64;
        w.movi_start = w.position - 4;
        Ok(w)
    }

    pub fn push(&mut self, frame: &Image) -> Result<(), AviError> {
        if (frame.width, frame.height) != self.size {
            return Err(AviError::FrameSize(frame.width, frame.height));
        }
        let mut jpeg = Vec::new();
        let mut e = jpeg_encoder::Encoder::new(&mut jpeg, self.quality);
        // 4:2:0 is what every MJPEG decoder supports.
        e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
        e.encode(&frame.rgb, frame.width as u16, frame.height as u16, jpeg_encoder::ColorType::Rgb)
            .map_err(|e| AviError::Jpeg(e.to_string()))?;
        let length = jpeg.len() as u32;
        if jpeg.len() % 2 == 1 {
            jpeg.push(0); // chunks start at even offsets
        }
        let index_size = 8 + 16 * (self.index.len() as u64 + 1);
        if self.position + 8 + jpeg.len() as u64 + index_size > MAX_BYTES {
            return Err(AviError::TooLarge);
        }
        self.index.push(((self.position - self.movi_start) as u32, length));
        self.out.write_all(b"00dc")?;
        self.out.write_all(&length.to_le_bytes())?;
        self.out.write_all(&jpeg)?;
        self.position += 8 + jpeg.len() as u64;
        Ok(())
    }

    pub fn finish(mut self) -> Result<W, AviError> {
        if self.index.is_empty() {
            return Err(AviError::NoFrames);
        }
        let movi_size = (self.position - self.movi_start) as u32;
        let mut index = Vec::with_capacity(8 + self.index.len() * 16);
        index.extend(b"idx1");
        put(&mut index, &[self.index.len() as u32 * 16]);
        for (offset, length) in &self.index {
            index.extend(b"00dc");
            put(&mut index, &[KEY_FRAME, *offset, *length]);
        }
        self.out.write_all(&index)?;
        let total = self.position + index.len() as u64;
        let largest = self.index.iter().map(|i| i.1).max().unwrap_or(0);
        self.out.seek(SeekFrom::Start(0))?;
        let header = self.header(total as u32 - 8, movi_size, largest);
        self.out.write_all(&header)?;
        self.out.seek(SeekFrom::End(0))?;
        self.out.flush()?;
        Ok(self.out)
    }

    fn header(&self, riff_size: u32, movi_size: u32, largest: u32) -> Vec<u8> {
        let (width, height) = self.size;
        let frames = self.index.len() as u32;
        let mut avih = Vec::new();
        put(&mut avih, &[1_000_000 / self.fps, largest.saturating_mul(self.fps), 0, HAS_INDEX, frames, 0, 1, largest]);
        put(&mut avih, &[width, height, 0, 0, 0, 0]);

        let mut strh = Vec::new();
        strh.extend(b"vidsMJPG");
        // Flags, priority and language, initial frames, scale, rate, start,
        // length, buffer size, quality (default), sample size.
        put(&mut strh, &[0, 0, 0, 1, self.fps, 0, frames, largest, u32::MAX, 0]);
        for v in [0, 0, width.min(32767) as u16, height.min(32767) as u16] {
            strh.extend(v.to_le_bytes());
        }

        let mut strf = Vec::new();
        put(&mut strf, &[40, width, height, 1 | 24 << 16]);
        strf.extend(b"MJPG");
        put(&mut strf, &[width.saturating_mul(height).saturating_mul(3), 0, 0, 0, 0]);

        let strl = list(b"strl", &[chunk(b"strh", &strh), chunk(b"strf", &strf)]);
        let hdrl = list(b"hdrl", &[chunk(b"avih", &avih), strl]);
        let mut out = Vec::new();
        out.extend(b"RIFF");
        put(&mut out, &[riff_size]);
        out.extend(b"AVI ");
        out.extend(hdrl);
        out.extend(b"LIST");
        put(&mut out, &[movi_size]);
        out.extend(b"movi");
        out
    }
}

fn put(out: &mut Vec<u8>, values: &[u32]) {
    values.iter().for_each(|v| out.extend(v.to_le_bytes()));
}

fn chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = tag.to_vec();
    put(&mut out, &[data.len() as u32]);
    out.extend(data);
    out
}

fn list(kind: &[u8; 4], parts: &[Vec<u8>]) -> Vec<u8> {
    let mut data = kind.to_vec();
    parts.iter().for_each(|p| data.extend(p));
    chunk(b"LIST", &data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn frame(n: u32) -> Image {
        let (width, height) = (161, 90); // odd width on purpose
        let mut rgb = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let ball = (x as i32 - 20 - 10 * n as i32).pow(2) + (y as i32 - 45).pow(2) < 300;
                rgb.extend(if ball { [230, 120, 40] } else { [(x + 40) as u8, (y * 2) as u8, 110] });
            }
        }
        Image { width, height, rgb }
    }

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn psnr(a: &[u8], b: &[u8]) -> f64 {
        let sum: f64 = a.iter().zip(b).map(|(x, y)| (*x as f64 - *y as f64).powi(2)).sum();
        10.0 * (255.0f64.powi(2) / (sum / a.len() as f64)).log10()
    }

    #[test]
    fn b8_structure_index_and_every_frame() {
        let frames: Vec<Image> = (0..12).map(frame).collect();
        let mut w = AviWriter::new(Cursor::new(Vec::new()), (161, 90), 24, 92).unwrap();
        frames.iter().for_each(|f| w.push(f).unwrap());
        let b = w.finish().unwrap().into_inner();

        assert_eq!((&b[0..4], &b[8..12]), (&b"RIFF"[..], &b"AVI "[..]));
        assert_eq!(u32_at(&b, 4) as usize, b.len() - 8);
        let find = |tag: &[u8]| b.windows(tag.len()).position(|w| w == tag).unwrap();
        let avih = find(b"avih") + 8;
        assert_eq!((u32_at(&b, avih), u32_at(&b, avih + 16)), (1_000_000 / 24, 12));
        assert_eq!((u32_at(&b, avih + 32), u32_at(&b, avih + 36)), (161, 90));
        let movi = find(b"movi");
        let index = movi + u32_at(&b, movi - 4) as usize;
        assert_eq!(&b[index..index + 4], b"idx1");
        assert_eq!(u32_at(&b, index + 4), 12 * 16);
        assert_eq!(index + 8 + 12 * 16, b.len());
        for (i, source) in frames.iter().enumerate() {
            let entry = index + 8 + i * 16;
            let (at, length) = (movi + u32_at(&b, entry + 8) as usize, u32_at(&b, entry + 12) as usize);
            assert_eq!(&b[at..at + 4], b"00dc");
            assert_eq!(u32_at(&b, at + 4) as usize, length);
            let mut d = jpeg_decoder::Decoder::new(&b[at + 8..at + 8 + length]);
            let pixels = d.decode().unwrap();
            let info = d.info().unwrap();
            assert_eq!((info.width, info.height), (161, 90));
            let quality = psnr(&pixels, &source.rgb);
            assert!(quality >= 30.0, "frame {i}: {quality:.1} dB");
        }
    }

    #[test]
    fn wrong_input_is_refused() {
        let new = |s| AviWriter::new(Cursor::new(Vec::new()), s, 24, 90);
        assert!(matches!(new((0, 5)), Err(AviError::FrameSize(0, 5))));
        assert!(matches!(new((9, 9)).unwrap().push(&frame(0)), Err(AviError::FrameSize(161, 90))));
        assert!(matches!(new((9, 9)).unwrap().finish(), Err(AviError::NoFrames)));
    }
}
