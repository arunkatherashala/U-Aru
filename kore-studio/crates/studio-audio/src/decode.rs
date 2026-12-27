//! Sound files: WAV with `hound`; MP3, OGG Vorbis, FLAC and M4A (AAC) with
//! `symphonia`. All decoders are Rust.

use crate::{AudioError, Pcm, Result, Samples};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::TrackType;
use symphonia::core::io::MediaSourceStream;

/// Rates that make sense; others are taken as a broken file.
const RATES: std::ops::RangeInclusive<u32> = 4_000..=384_000;

/// Reads a whole sound file.
pub fn load(path: &Path) -> Result<Pcm> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let made = if ext == "wav" { wav(path) } else { packed(path, &ext) };
    let mut pcm = made.map_err(|e| AudioError::File(path.to_path_buf(), e))?;
    if ext == "m4a" || ext == "mp4" {
        if let Some((skip, length)) = shown_part(path, pcm.rate) {
            match &mut pcm.samples {
                Samples::Float(v) => cut(v, skip, length),
                Samples::Whole(v) => cut(v, skip, length),
            }
        }
    }
    if !RATES.contains(&pcm.rate) {
        return Err(AudioError::File(path.to_path_buf(), format!("{} samples per second", pcm.rate)));
    }
    Ok(pcm)
}

fn cut<T>(v: &mut Vec<T>, skip: u64, length: u64) {
    v.drain(..v.len().min(skip as usize));
    v.truncate(length as usize);
}

/// Boxes of an MP4 file: name and content. Stops at the first broken one.
fn boxes(mut data: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut out = Vec::new();
    while let Some(size) = number(data, 0) {
        let Some(body) = data.get(8..size as usize) else { break };
        out.push((&data[4..8], body));
        data = &data[size as usize..];
    }
    out
}

fn inside<'a>(data: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    boxes(data).into_iter().find(|(n, _)| *n == name).map(|(_, b)| b)
}

/// The 32-bit number at a place.
fn number(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

/// The part of the sound track that an MP4 file says is heard (its edit list):
/// samples to skip, and how many follow. The decoder library leaves this out,
/// and without it the sound would come late by the run-in of the AAC encoder.
fn shown_part(path: &Path, rate: u32) -> Option<(u64, u64)> {
    let mut file = File::open(path).ok()?;
    let mut head = [0u8; 16];
    let mut at = 0u64;
    let movie = loop {
        file.seek(SeekFrom::Start(at)).ok()?;
        file.read_exact(&mut head[..8]).ok()?;
        let mut size = u64::from(number(&head, 0)?);
        if size == 1 {
            file.read_exact(&mut head[8..]).ok()?;
            size = u64::from_be_bytes(head[8..].try_into().ok()?);
        }
        if &head[4..8] == b"moov" {
            let mut body = Vec::new();
            file.take(size.checked_sub(8)?.min(1 << 28)).read_to_end(&mut body).ok()?;
            break body;
        }
        at = at.checked_add(size.max(8))?;
    };
    // The clock stands after two dates, which take 4 or (version 1) 8 bytes each.
    let clock = |b: &[u8]| number(b, if b.first() == Some(&1) { 20 } else { 12 }).filter(|c| *c > 0);
    let film_clock = clock(inside(&movie, b"mvhd")?)?;
    let sound =
        boxes(&movie).into_iter().filter(|(n, _)| *n == b"trak").map(|(_, t)| t).find(|t| {
            inside(t, b"mdia").and_then(|m| inside(m, b"hdlr")).and_then(|h| h.get(8..12)) == Some(b"soun")
        })?;
    let own_clock = clock(inside(inside(sound, b"mdia")?, b"mdhd")?)?;
    let list = inside(inside(sound, b"edts")?, b"elst")?;
    // One edit in 32-bit form is what encoders write; others play as they are.
    if list.first() != Some(&0) || number(list, 4)? != 1 {
        return None;
    }
    let (length, skip) = (number(list, 8)?, number(list, 12)?);
    if skip > i32::MAX as u32 {
        return None;
    }
    let samples = |v: u32, clock: u32| (u64::from(v) * u64::from(rate) + u64::from(clock) / 2) / u64::from(clock);
    Some((samples(skip, own_clock), if length == 0 { u64::MAX } else { samples(length, film_clock) }))
}

/// Left and right of each sample; mono goes to both.
fn pairs<T: Copy>(flat: &[T], channels: usize) -> std::result::Result<Vec<[T; 2]>, String> {
    match channels {
        1 => Ok(flat.iter().map(|v| [*v; 2]).collect()),
        2 => Ok(flat.chunks_exact(2).map(|v| [v[0], v[1]]).collect()),
        n => Err(format!("has {n} channels; only mono and stereo can be used")),
    }
}

fn wav(path: &Path) -> std::result::Result<Pcm, String> {
    let mut r = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = r.spec();
    let channels = spec.channels as usize;
    let samples = match spec.sample_format {
        hound::SampleFormat::Float => {
            let flat: Vec<f32> = r.samples().collect::<hound::Result<_>>().map_err(|e| e.to_string())?;
            // A broken file must not spoil the whole mix.
            Samples::Float(pairs(
                &flat.iter().map(|v| if v.is_finite() { *v } else { 0.0 }).collect::<Vec<_>>(),
                channels,
            )?)
        }
        hound::SampleFormat::Int => {
            let up = 32 - u32::from(spec.bits_per_sample).min(32);
            let flat: Vec<i32> = r
                .samples::<i32>()
                .map(|s| s.map(|v| v << up))
                .collect::<hound::Result<_>>()
                .map_err(|e| e.to_string())?;
            Samples::Whole(pairs(&flat, channels)?)
        }
    };
    Ok(Pcm { rate: spec.sample_rate, samples })
}

fn packed(path: &Path, ext: &str) -> std::result::Result<Pcm, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(ext);
    let text = |e: Error| e.to_string();
    let mut format =
        symphonia::default::get_probe().probe(&hint, source, Default::default(), Default::default()).map_err(text)?;
    let track = format.default_track(TrackType::Audio).ok_or("holds no sound")?;
    let id = track.id;
    let params = track.codec_params.as_ref().and_then(|c| c.audio()).ok_or("holds no sound")?;
    // Gapless: the silence that encoders put before and after is left out.
    let options = AudioDecoderOptions::default().gapless(true);
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(params, &options).map_err(text)?;
    let (mut rate, mut channels) = (0, 0);
    let (mut whole, mut float): (Vec<i32>, Vec<f32>) = (Vec::new(), Vec::new());
    while let Some(packet) = format.next_packet().map_err(text)? {
        if packet.track_id != id {
            continue;
        }
        let buffer = match decoder.decode(&packet) {
            Ok(b) => b,
            // One bad packet is skipped, as players do, but its time is kept by the silence below.
            Err(Error::DecodeError(_)) if channels > 0 => {
                let n = packet.dur.get() as usize * channels;
                if whole.is_empty() {
                    float.resize(float.len() + n, 0.0);
                } else {
                    whole.resize(whole.len() + n, 0);
                }
                continue;
            }
            Err(e) => return Err(text(e)),
        };
        let now = (buffer.spec().rate(), buffer.spec().channels().count());
        if channels > 0 && now != (rate, channels) {
            return Err("changes its format in the middle".into());
        }
        (rate, channels) = now;
        match buffer {
            GenericAudioBufferRef::S16(_) | GenericAudioBufferRef::S24(_) | GenericAudioBufferRef::S32(_) => {
                let mut part = Vec::new();
                buffer.copy_to_vec_interleaved::<i32>(&mut part);
                whole.extend(part);
            }
            _ => {
                let mut part = Vec::new();
                buffer.copy_to_vec_interleaved::<f32>(&mut part);
                float.extend(part.iter().map(|v| if v.is_finite() { *v } else { 0.0 }));
            }
        }
    }
    if channels == 0 {
        return Err("holds no sound".into());
    }
    let samples = if whole.is_empty() {
        Samples::Float(pairs(&float, channels)?)
    } else {
        Samples::Whole(pairs(&whole, channels)?)
    };
    Ok(Pcm { rate, samples })
}
