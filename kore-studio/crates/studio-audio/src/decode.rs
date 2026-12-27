//! Sound files: WAV with `hound`; MP3, OGG Vorbis, FLAC and M4A (AAC) with
//! `symphonia`. All decoders are Rust.

use crate::{AudioError, Pcm, Result, Samples};
use std::fs::File;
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
    let pcm = made.map_err(|e| AudioError::File(path.to_path_buf(), e))?;
    if !RATES.contains(&pcm.rate) {
        return Err(AudioError::File(path.to_path_buf(), format!("{} samples per second", pcm.rate)));
    }
    Ok(pcm)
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
