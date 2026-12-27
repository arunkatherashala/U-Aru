//! The index of an MP4 file (ISO 14496-12, -14 and -15): what the file holds
//! and where each piece is. Pure data to bytes.

/// Where one piece lies in the file.
#[derive(Clone, Copy)]
pub struct Piece {
    pub at: u64,
    pub size: u32,
}

pub struct Video<'a> {
    pub size: (u32, u32),
    /// Every picture lasts `STEP / (fps * STEP)` seconds.
    pub fps: u32,
    pub pieces: &'a [Piece],
    /// Numbers (from 0) of pictures that need no earlier one.
    pub keys: &'a [u32],
    pub sps: &'a [u8],
    pub pps: &'a [u8],
}

pub struct Sound<'a> {
    pub rate: u32,
    pub pieces: &'a [Piece],
    /// The decoder settings (AudioSpecificConfig).
    pub config: &'a [u8],
    /// Samples to skip at the start, and how many follow that are heard.
    pub skip: u32,
    pub samples: u64,
}

/// Clock ticks per picture. The clock of the film runs at `fps * STEP`.
pub const STEP: u32 = 1000;
/// Samples in one AAC piece.
pub const AAC: u32 = 1024;

const LANGUAGE: u16 = 0x55C4; // "und", not given

struct Bytes(Vec<u8>);

impl Bytes {
    fn new() -> Self {
        Bytes(Vec::new())
    }
    fn u8(mut self, v: u8) -> Self {
        self.0.push(v);
        self
    }
    fn u16(mut self, v: u16) -> Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn u32(mut self, v: u32) -> Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn all(mut self, v: &[u32]) -> Self {
        v.iter().for_each(|v| self.0.extend(v.to_be_bytes()));
        self
    }
    fn raw(mut self, v: &[u8]) -> Self {
        self.0.extend(v);
        self
    }
    fn add(self, name: &[u8; 4], body: Bytes) -> Self {
        self.u32(body.0.len() as u32 + 8).raw(name).raw(&body.0)
    }
    /// The unit matrix of a movie or track.
    fn matrix(self) -> Self {
        self.all(&[0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000])
    }
}

pub fn file_type() -> Vec<u8> {
    Bytes::new().add(b"ftyp", Bytes::new().raw(b"isom").u32(0x200).raw(b"isomiso2avc1mp41")).0
}

/// The `moov` box. Clock values must fit in 32 bits ([`fits`]).
pub fn movie(v: &Video, sound: Option<&Sound>) -> Vec<u8> {
    let clock = v.fps * STEP;
    let length = v.pieces.len() as u32 * STEP;
    let head = Bytes::new()
        .all(&[0, 0, 0, clock, length, 0x10000])
        .u16(0x100)
        .raw(&[0; 10])
        .matrix()
        .raw(&[0; 24])
        .u32(if sound.is_some() { 3 } else { 2 });
    let mut moov = Bytes::new().add(b"mvhd", head).add(b"trak", video_track(v, clock, length));
    if let Some(s) = sound {
        moov = moov.add(b"trak", sound_track(s, length));
    }
    Bytes::new().add(b"moov", moov).0
}

/// Whether all times of a film fit into the index.
pub fn fits(pictures: u64, fps: u32, coded_samples: u64) -> bool {
    let most = u64::from(u32::MAX);
    pictures * u64::from(STEP) <= most && u64::from(fps) * u64::from(STEP) <= most && coded_samples <= most
}

fn track_head(id: u32, length: u32, volume: u16, size: (u32, u32)) -> Bytes {
    // Flags 3: switched on and part of the film.
    Bytes::new()
        .all(&[3, 0, 0, id, 0, length, 0, 0])
        .all(&[0]) // layer and group
        .u16(volume)
        .u16(0)
        .matrix()
        .all(&[size.0 << 16, size.1 << 16])
}

/// Says which part of the coded track is shown.
fn edit(length: u32, skip: u32) -> Bytes {
    Bytes::new().add(b"elst", Bytes::new().all(&[0, 1, length, skip, 0x10000]))
}

fn media(clock: u32, length: u32, kind: &[u8; 4], name: &str, head: (&[u8; 4], Bytes), table: Bytes) -> Bytes {
    let data = Bytes::new().add(b"dref", Bytes::new().all(&[0, 1]).add(b"url ", Bytes::new().u32(1)));
    Bytes::new()
        .add(b"mdhd", Bytes::new().all(&[0, 0, 0, clock, length]).u16(LANGUAGE).u16(0))
        .add(b"hdlr", Bytes::new().all(&[0, 0]).raw(kind).raw(&[0; 12]).raw(name.as_bytes()).u8(0))
        .add(b"minf", Bytes::new().add(head.0, head.1).add(b"dinf", data).add(b"stbl", table))
}

fn places(table: Bytes, pieces: &[Piece]) -> Bytes {
    // Every piece is a chunk of its own, so pictures and sound can alternate.
    let count = pieces.len() as u32;
    let mut sizes = Bytes::new().all(&[0, 0, count]);
    pieces.iter().for_each(|p| sizes.0.extend(p.size.to_be_bytes()));
    let table = table.add(b"stsc", Bytes::new().all(&[0, 1, 1, 1, 1])).add(b"stsz", sizes);
    let mut at = Bytes::new().all(&[0, count]);
    if pieces.iter().all(|p| p.at <= u64::from(u32::MAX)) {
        pieces.iter().for_each(|p| at.0.extend((p.at as u32).to_be_bytes()));
        table.add(b"stco", at)
    } else {
        pieces.iter().for_each(|p| at.0.extend(p.at.to_be_bytes()));
        table.add(b"co64", at)
    }
}

fn video_track(v: &Video, clock: u32, length: u32) -> Bytes {
    let settings = Bytes::new()
        .raw(&[1, v.sps[1], v.sps[2], v.sps[3], 0xFF, 0xE1])
        .u16(v.sps.len() as u16)
        .raw(v.sps)
        .u8(1)
        .u16(v.pps.len() as u16)
        .raw(v.pps);
    // BT.709 colours with 16 to 235 for brightness.
    let color = Bytes::new().raw(b"nclx").u16(1).u16(1).u16(1).u8(0);
    let entry = Bytes::new()
        .raw(&[0; 6])
        .u16(1)
        .raw(&[0; 16])
        .u16(v.size.0 as u16)
        .u16(v.size.1 as u16)
        .all(&[0x48_0000, 0x48_0000, 0])
        .u16(1)
        .raw(&[0; 32])
        .u16(24)
        .u16(0xFFFF)
        .add(b"avcC", settings)
        .add(b"colr", color);
    let count = v.pieces.len() as u32;
    let mut keys = Bytes::new().all(&[0, v.keys.len() as u32]);
    v.keys.iter().for_each(|k| keys.0.extend((k + 1).to_be_bytes()));
    let table = Bytes::new()
        .add(b"stsd", Bytes::new().all(&[0, 1]).add(b"avc1", entry))
        .add(b"stts", Bytes::new().all(&[0, 1, count, STEP]))
        .add(b"stss", keys);
    let head = (b"vmhd", Bytes::new().u32(1).raw(&[0; 8]));
    Bytes::new()
        .add(b"tkhd", track_head(1, length, 0, v.size))
        .add(b"edts", edit(length, 0))
        .add(b"mdia", media(clock, length, b"vide", "Pictures", head, places(table, v.pieces)))
}

/// `film` is the length on the clock of the film.
fn sound_track(s: &Sound, film: u32) -> Bytes {
    let count = s.pieces.len() as u32;
    let bytes: u64 = s.pieces.iter().map(|p| u64::from(p.size)).sum();
    let coded = u64::from(count.max(1)) * u64::from(AAC);
    let average = (bytes * 8 * u64::from(s.rate) / coded) as u32;
    let largest = s.pieces.iter().map(|p| p.size).max().unwrap_or(0);
    let most = (u64::from(largest) * 8 * u64::from(s.rate) / u64::from(AAC)) as u32;
    // Nested descriptors, each with a tag and a length.
    let part = |tag: u8, body: Bytes| Bytes::new().u8(tag).u8(body.0.len() as u8).raw(&body.0);
    let decoder = Bytes::new()
        .raw(&[0x40, 0x15]) // MPEG-4 audio
        .raw(&largest.to_be_bytes()[1..])
        .all(&[most, average])
        .raw(&part(5, Bytes::new().raw(s.config)).0);
    let stream = Bytes::new().u16(2).u8(0).raw(&part(4, decoder).0).raw(&part(6, Bytes::new().u8(2)).0);
    let entry = Bytes::new()
        .raw(&[0; 6])
        .u16(1)
        .raw(&[0; 8])
        .u16(2)
        .u16(16)
        .u32(0)
        .u32(s.rate << 16)
        .add(b"esds", Bytes::new().u32(0).raw(&part(3, stream).0));
    let table = Bytes::new()
        .add(b"stsd", Bytes::new().all(&[0, 1]).add(b"mp4a", entry))
        // The last piece ends with the last sample that is heard.
        .add(b"stts", lengths(count, s));
    let coded = s.skip + s.samples as u32;
    let head = (b"smhd", Bytes::new().all(&[0, 0]));
    Bytes::new()
        .add(b"tkhd", track_head(2, film, 0x100, (0, 0)))
        .add(b"edts", edit(film, s.skip))
        .add(b"mdia", media(s.rate, coded, b"soun", "Sound", head, places(table, s.pieces)))
}

fn lengths(count: u32, s: &Sound) -> Bytes {
    let last = (u64::from(s.skip) + s.samples).saturating_sub(u64::from(count - 1) * u64::from(AAC)) as u32;
    if last == AAC {
        Bytes::new().all(&[0, 1, count, AAC])
    } else {
        Bytes::new().all(&[0, 2, count - 1, AAC, 1, last])
    }
}
