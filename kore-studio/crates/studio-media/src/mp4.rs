//! MP4 with H.264 pictures and AAC-LC sound.
//!
//! The coders are OpenH264 (C++ source, compiled into the program) and `ruaac`
//! (Rust); the file structure is written here. AAC starts with 1024 samples of
//! run-in, which the file tells players to skip, so sound and pictures start
//! together.
//!
//! Every second of film is coded for itself, several at the same time. How many
//! has no influence on the file.

use crate::boxes::{self, Piece, Sound, Video};
use crate::h264::{encode_group, planes, Group, Planes, LARGEST};
use ruaac::{AacEncoder, EncoderOptions};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use std::thread::JoinHandle;
use studio_render::Image;

#[derive(Debug)]
pub enum Mp4Error {
    Io(std::io::Error),
    Size(u32, u32),
    /// A picture has another size than the film.
    PictureSize(u32, u32),
    FrameRate(u32),
    Encoder(String),
    TooLong,
    NoFrames,
}

impl std::fmt::Display for Mp4Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Mp4Error::Io(e) => write!(f, "video file: {e}"),
            Mp4Error::Size(w, h) => write!(
                f,
                "MP4 needs an even width and height of 16 to {} by {} pixels, not {w}x{h}",
                LARGEST.0, LARGEST.1
            ),
            Mp4Error::PictureSize(w, h) => write!(f, "video frame of size {w}x{h} does not fit"),
            Mp4Error::FrameRate(n) => write!(f, "MP4 needs 1 to 60 frames per second, not {n}"),
            Mp4Error::Encoder(e) => write!(f, "video encoder: {e}"),
            Mp4Error::TooLong => f.write_str("the video is too long for one MP4 file"),
            Mp4Error::NoFrames => f.write_str("a video needs at least one frame"),
        }
    }
}

impl std::error::Error for Mp4Error {}

impl From<std::io::Error> for Mp4Error {
    fn from(e: std::io::Error) -> Self {
        Mp4Error::Io(e)
    }
}

/// Sound settings: samples per second, and bits per second for left and right.
#[derive(Clone, Copy, Debug)]
pub struct AudioSettings {
    pub rate: u32,
    pub bitrate: u32,
}

impl AudioSettings {
    pub fn new(rate: u32) -> Self {
        AudioSettings { rate, bitrate: 192_000 }
    }
}

struct AudioPart {
    encoder: AacEncoder,
    rate: u32,
    waiting: Vec<[f32; 2]>,
    pieces: Vec<Piece>,
    samples: u64,
}

pub struct Mp4Writer<W: Write + Seek> {
    out: W,
    size: (u32, u32),
    fps: u32,
    quality: u8,
    /// Pictures of the second that is being collected.
    group: Vec<Planes>,
    /// Seconds being coded, oldest first, and how many there may be.
    coding: VecDeque<JoinHandle<Result<Group, String>>>,
    most: usize,
    /// Sound of each picture that is not written yet.
    sound: VecDeque<Vec<[f32; 2]>>,
    sps: Vec<u8>,
    pps: Vec<u8>,
    count: u64,
    pieces: Vec<Piece>,
    keys: Vec<u32>,
    audio: Option<AudioPart>,
    /// Place of the box with all pictures and sound, and of the next piece.
    data: u64,
    position: u64,
}

impl Mp4Writer<BufWriter<File>> {
    pub fn create(
        path: &Path,
        size: (u32, u32),
        fps: u32,
        quality: u8,
        audio: Option<AudioSettings>,
    ) -> Result<Self, Mp4Error> {
        // Settings are checked before the file is made.
        check(size, fps)?;
        Mp4Writer::new(BufWriter::new(File::create(path)?), size, fps, quality, audio)
    }
}

/// Pictures per group: one second, so that players can jump to every second.
/// Two neighbours that both stand alone would need different numbers, hence 2.
fn group_length(fps: u32) -> usize {
    fps.max(2) as usize
}

fn check(size: (u32, u32), fps: u32) -> Result<(), Mp4Error> {
    let (large, small) = (size.0.max(size.1), size.0.min(size.1));
    if small < 16 || large > LARGEST.0 || small > LARGEST.1 || size.0 % 2 == 1 || size.1 % 2 == 1 {
        return Err(Mp4Error::Size(size.0, size.1));
    }
    if !(1..=60).contains(&fps) {
        return Err(Mp4Error::FrameRate(fps));
    }
    Ok(())
}

impl<W: Write + Seek> Mp4Writer<W> {
    /// `quality` is 1 to 100.
    pub fn new(
        mut out: W,
        size: (u32, u32),
        fps: u32,
        quality: u8,
        audio: Option<AudioSettings>,
    ) -> Result<Self, Mp4Error> {
        check(size, fps)?;
        let audio = match audio {
            None => None,
            Some(a) => {
                let options = EncoderOptions::new(a.rate, 2).bitrate(a.bitrate);
                let encoder = AacEncoder::new(&options).map_err(|e| Mp4Error::Encoder(e.to_string()))?;
                Some(AudioPart { encoder, rate: a.rate, waiting: Vec::new(), pieces: Vec::new(), samples: 0 })
            }
        };
        let head = boxes::file_type();
        out.write_all(&head)?;
        let data = head.len() as u64;
        // Size 1 means: the real size follows in 64 bits. `finish` fills it in.
        out.write_all(&1u32.to_be_bytes())?;
        out.write_all(b"mdat")?;
        out.write_all(&[0; 8])?;
        // As many as there are processors, but not more than about 500 MB of pictures.
        let bytes = size.0 as usize * size.1 as usize * 3 / 2 * group_length(fps);
        let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
        Ok(Mp4Writer {
            out,
            size,
            fps,
            quality,
            group: Vec::new(),
            coding: VecDeque::new(),
            most: processors.min(500_000_000 / bytes).max(1),
            sound: VecDeque::new(),
            sps: Vec::new(),
            pps: Vec::new(),
            count: 0,
            pieces: Vec::new(),
            keys: Vec::new(),
            audio,
            data,
            position: data + 16,
        })
    }

    /// Adds one picture and the sound heard during it.
    pub fn push(&mut self, frame: &Image, sound: &[[f32; 2]]) -> Result<(), Mp4Error> {
        if (frame.width, frame.height) != self.size {
            return Err(Mp4Error::PictureSize(frame.width, frame.height));
        }
        self.count += 1;
        let mut samples = 0;
        if let Some(a) = &mut self.audio {
            a.samples += sound.len() as u64;
            samples = a.samples + 4096;
        }
        if !boxes::fits(self.count, self.fps, samples) {
            return Err(Mp4Error::TooLong);
        }
        self.group.push(planes(frame));
        self.sound.push_back(sound.to_vec());
        if self.group.len() == group_length(self.fps) {
            self.start_group()?;
        }
        Ok(())
    }

    /// Starts to code the collected pictures; waits if too much is going on.
    fn start_group(&mut self) -> Result<(), Mp4Error> {
        while self.coding.len() >= self.most {
            self.write_group()?;
        }
        let frames = std::mem::take(&mut self.group);
        let (size, fps, quality) = (self.size, self.fps, self.quality);
        self.coding.push_back(std::thread::spawn(move || encode_group(&frames, size, fps, quality)));
        Ok(())
    }

    /// Writes the oldest group, each picture followed by its sound.
    fn write_group(&mut self) -> Result<(), Mp4Error> {
        let Some(job) = self.coding.pop_front() else { return Ok(()) };
        let group = job.join().map_err(|_| Mp4Error::Encoder("stopped without a result".into()))?;
        let group = group.map_err(Mp4Error::Encoder)?;
        if self.sps.is_empty() {
            (self.sps, self.pps) = (group.sps, group.pps);
        } else if (&self.sps, &self.pps) != (&group.sps, &group.pps) {
            return Err(Mp4Error::Encoder("the settings of the video changed in the middle".into()));
        }
        for picture in group.pictures {
            if picture.key {
                self.keys.push(self.pieces.len() as u32);
            }
            let piece = self.write(&picture.data)?;
            self.pieces.push(piece);
            let sound = self.sound.pop_front().unwrap_or_default();
            if let Some(a) = &mut self.audio {
                a.waiting.extend(sound);
            }
            self.write_sound(false)?;
        }
        Ok(())
    }

    fn write(&mut self, data: &[u8]) -> Result<Piece, Mp4Error> {
        self.out.write_all(data)?;
        let piece = Piece { at: self.position, size: data.len() as u32 };
        self.position += data.len() as u64;
        Ok(piece)
    }

    /// Codes the sound that fills whole AAC pieces; at the end all of it.
    fn write_sound(&mut self, end: bool) -> Result<(), Mp4Error> {
        let Some(mut a) = self.audio.take() else { return Ok(()) };
        let fail = |e: ruaac::EncodeError| Mp4Error::Encoder(e.to_string());
        let block = boxes::AAC as usize;
        let mut piece = Vec::new();
        let mut used = 0;
        while a.waiting.len() - used >= block || (end && used < a.waiting.len()) {
            let part = &a.waiting[used..a.waiting.len().min(used + block)];
            used += part.len();
            let flat: Vec<f32> = part.iter().map(|s| s[0]).chain(part.iter().map(|s| s[1])).collect();
            if a.encoder.encode(&flat, &mut piece).map_err(fail)? {
                a.pieces.push(self.write(&piece)?);
            }
        }
        a.waiting.drain(..used);
        while end && a.samples > 0 && a.encoder.finish(&mut piece).map_err(fail)? {
            a.pieces.push(self.write(&piece)?);
        }
        self.audio = Some(a);
        Ok(())
    }

    pub fn finish(mut self) -> Result<W, Mp4Error> {
        if self.count == 0 {
            return Err(Mp4Error::NoFrames);
        }
        if !self.group.is_empty() {
            self.start_group()?;
        }
        while !self.coding.is_empty() {
            self.write_group()?;
        }
        self.write_sound(true)?;
        let config = self.audio.as_ref().map(|a| a.encoder.config().to_bytes());
        let sound = self.audio.as_mut().zip(config.as_ref()).filter(|(a, _)| a.samples > 0).map(|(a, config)| {
            let skip = a.encoder.priming() as u64;
            // A last piece with nothing to hear is left out.
            let needed = (skip + a.samples).div_ceil(u64::from(boxes::AAC)) as usize;
            a.pieces.truncate(needed);
            Sound { rate: a.rate, pieces: &a.pieces, config: config.as_ref(), skip: skip as u32, samples: a.samples }
        });
        let video = Video {
            size: self.size,
            fps: self.fps,
            pieces: &self.pieces,
            keys: &self.keys,
            sps: &self.sps,
            pps: &self.pps,
        };
        self.out.write_all(&boxes::movie(&video, sound.as_ref()))?;
        self.out.seek(SeekFrom::Start(self.data + 8))?;
        self.out.write_all(&(self.position - self.data).to_be_bytes())?;
        self.out.flush()?;
        Ok(self.out)
    }
}
