//! Motion-JPEG video in an AVI file, with 16-bit PCM sound if wanted.
//!
//! Every frame is a complete JPEG, which common players and editors read. The
//! files are large compared with H.264; see [`crate::mp4`].

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use studio_render::Image;

/// AVI 1.0 stores sizes in 32 bits and many readers stop at 2 GiB.
const MAX_BYTES: u64 = (1 << 31) - 1;
const HAS_INDEX: u32 = 0x10;
const KEY_FRAME: u32 = 0x10;
const INTERLEAVED: u32 = 0x100;
const VIDEO: &[u8; 4] = b"00dc";
const SOUND: &[u8; 4] = b"01wb";
/// Bytes of one 16-bit sample for left and right.
const PAIR: u32 = 4;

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
    /// Samples per second, if the file has sound.
    rate: Option<u32>,
    frames: u32,
    samples: u32,
    /// Kind, offset (from the `movi` tag) and length of each chunk.
    index: Vec<(&'static [u8; 4], u32, u32)>,
    movi_start: u64,
    position: u64,
}

impl AviWriter<BufWriter<File>> {
    pub fn create(path: &Path, size: (u32, u32), fps: u32, quality: u8, rate: Option<u32>) -> Result<Self, AviError> {
        AviWriter::new(BufWriter::new(File::create(path)?), size, fps, quality, rate)
    }
}

impl<W: Write + Seek> AviWriter<W> {
    /// `quality` is the JPEG quality, 1 to 100; `rate` the samples per second
    /// of the sound, if there will be any.
    pub fn new(out: W, size: (u32, u32), fps: u32, quality: u8, rate: Option<u32>) -> Result<Self, AviError> {
        // JPEG stores sizes in 16 bits.
        if size.0 == 0 || size.1 == 0 || size.0 > 65535 || size.1 > 65535 {
            return Err(AviError::FrameSize(size.0, size.1));
        }
        let mut w = AviWriter {
            out,
            size,
            fps: fps.max(1),
            quality: quality.clamp(1, 100),
            rate,
            frames: 0,
            samples: 0,
            index: Vec::new(),
            movi_start: 0,
            position: 0,
        };
        // Sizes are filled in by `finish`.
        let header = w.header(0, 0);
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
        self.chunk(VIDEO, jpeg)?;
        self.frames += 1;
        Ok(())
    }

    /// Adds sound. Call it before each frame with what is heard during it.
    pub fn push_sound(&mut self, samples: &[[i16; 2]]) -> Result<(), AviError> {
        if self.rate.is_none() || samples.is_empty() {
            return Ok(());
        }
        self.chunk(SOUND, samples.iter().flatten().flat_map(|v| v.to_le_bytes()).collect())?;
        self.samples += samples.len() as u32;
        Ok(())
    }

    fn chunk(&mut self, kind: &'static [u8; 4], mut data: Vec<u8>) -> Result<(), AviError> {
        let length = data.len() as u32;
        if data.len() % 2 == 1 {
            data.push(0); // chunks start at even offsets
        }
        let index_size = 8 + 16 * (self.index.len() as u64 + 1);
        if self.position + 8 + data.len() as u64 + index_size > MAX_BYTES {
            return Err(AviError::TooLarge);
        }
        self.index.push((kind, (self.position - self.movi_start) as u32, length));
        self.out.write_all(kind)?;
        self.out.write_all(&length.to_le_bytes())?;
        self.out.write_all(&data)?;
        self.position += 8 + data.len() as u64;
        Ok(())
    }

    pub fn finish(mut self) -> Result<W, AviError> {
        if self.frames == 0 {
            return Err(AviError::NoFrames);
        }
        let movi_size = (self.position - self.movi_start) as u32;
        let mut index = Vec::with_capacity(8 + self.index.len() * 16);
        index.extend(b"idx1");
        put(&mut index, &[self.index.len() as u32 * 16]);
        for (kind, offset, length) in &self.index {
            index.extend(*kind);
            put(&mut index, &[KEY_FRAME, *offset, *length]);
        }
        self.out.write_all(&index)?;
        let total = self.position + index.len() as u64;
        self.out.seek(SeekFrom::Start(0))?;
        let header = self.header(total as u32 - 8, movi_size);
        self.out.write_all(&header)?;
        self.out.seek(SeekFrom::End(0))?;
        self.out.flush()?;
        Ok(self.out)
    }

    fn header(&self, riff_size: u32, movi_size: u32) -> Vec<u8> {
        let (width, height) = self.size;
        let frames = self.frames;
        let most = |kind| self.index.iter().filter(|i| i.0 == kind).map(|i| i.2).max().unwrap_or(0);
        let (largest, largest_sound) = (most(VIDEO), most(SOUND));
        let sound_bytes = self.rate.map_or(0, |r| r * PAIR);
        let speed = largest.saturating_mul(self.fps).saturating_add(sound_bytes);
        let flags = if self.rate.is_some() { HAS_INDEX | INTERLEAVED } else { HAS_INDEX };
        let streams = 1 + u32::from(self.rate.is_some());
        let mut avih = Vec::new();
        put(&mut avih, &[1_000_000 / self.fps, speed, 0, flags, frames, 0, streams, largest.max(largest_sound)]);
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
        let mut parts = vec![chunk(b"avih", &avih), strl];
        if let Some(rate) = self.rate {
            // The same fields, counted in samples; the frame is left empty.
            let mut strh = b"auds".to_vec();
            put(&mut strh, &[0, 0, 0, 0, PAIR, rate * PAIR, 0, self.samples, largest_sound, u32::MAX, PAIR, 0, 0]);
            // Kind 1 (PCM) and 2 channels, rate, bytes per second, bytes and bits per sample.
            let mut strf = Vec::new();
            put(&mut strf, &[1 | 2 << 16, rate, rate * PAIR, PAIR | 16 << 16]);
            parts.push(list(b"strl", &[chunk(b"strh", &strh), chunk(b"strf", &strf)]));
        }
        let hdrl = list(b"hdrl", &parts);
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
        let mut w = AviWriter::new(Cursor::new(Vec::new()), (161, 90), 24, 92, None).unwrap();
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
    fn d8_sound_lies_between_the_frames_and_comes_back_unchanged() {
        let (fps, rate, count) = (24, 44_100u32, 12u64);
        let start = |f: u64| (f * u64::from(rate) * 2 + fps) / (2 * fps);
        let sound: Vec<[i16; 2]> = (0..start(count)).map(|k| [k as i16, (k * 31) as i16]).collect();
        let mut w = AviWriter::new(Cursor::new(Vec::new()), (161, 90), fps as u32, 92, Some(rate)).unwrap();
        for f in 0..count {
            w.push_sound(&sound[start(f) as usize..start(f + 1) as usize]).unwrap();
            w.push(&frame(f as u32)).unwrap();
        }
        let b = w.finish().unwrap().into_inner();
        let find = |tag: &[u8]| b.windows(tag.len()).position(|w| w == tag).unwrap();
        assert_eq!(u32_at(&b, 4) as usize, b.len() - 8);
        assert_eq!((u32_at(&b, find(b"avih") + 32), u32_at(&b, find(b"avih") + 24)), (2, 12), "two streams, 12 frames");
        let auds = find(b"auds");
        assert_eq!(u32_at(&b, auds - 4), 56);
        // Rate divided by scale is samples per second; length is in samples.
        assert_eq!(u32_at(&b, auds + 24) / u32_at(&b, auds + 20), rate);
        assert_eq!(u32_at(&b, auds + 32), sound.len() as u32);
        let format = auds + 56;
        assert_eq!((&b[format..format + 4], u32_at(&b, format + 4)), (&b"strf"[..], 16));
        assert_eq!((u32_at(&b, format + 8), u32_at(&b, format + 12)), (1 | 2 << 16, rate));
        assert_eq!((u32_at(&b, format + 16), u32_at(&b, format + 20)), (rate * 4, 4 | 16 << 16));

        // Walk the index: sound and pictures take turns.
        let movi = find(b"movi");
        let index = movi + u32_at(&b, movi - 4) as usize;
        assert_eq!(&b[index..index + 4], b"idx1");
        let mut back = Vec::new();
        for i in 0..24 {
            let entry = index + 8 + i * 16;
            let (at, length) = (movi + u32_at(&b, entry + 8) as usize, u32_at(&b, entry + 12) as usize);
            assert_eq!(&b[entry..entry + 4], if i % 2 == 0 { b"01wb" } else { b"00dc" });
            assert_eq!((&b[at..at + 4], u32_at(&b, at + 4) as usize), (&b[entry..entry + 4], length));
            if i % 2 == 0 {
                back.extend(
                    b[at + 8..at + 8 + length]
                        .chunks(4)
                        .map(|c| [i16::from_le_bytes([c[0], c[1]]), i16::from_le_bytes([c[2], c[3]])]),
                );
            }
        }
        assert!(back == sound);
    }

    #[test]
    fn wrong_input_is_refused() {
        let new = |s| AviWriter::new(Cursor::new(Vec::new()), s, 24, 90, None);
        assert!(matches!(new((0, 5)), Err(AviError::FrameSize(0, 5))));
        assert!(matches!(new((9, 9)).unwrap().push(&frame(0)), Err(AviError::FrameSize(161, 90))));
        assert!(matches!(new((9, 9)).unwrap().finish(), Err(AviError::NoFrames)));
    }
}
