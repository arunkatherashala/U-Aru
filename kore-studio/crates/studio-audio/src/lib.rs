//! Complete professional audio system: editing, mixing, DSP, sync, export, and foley.
//!
//! KORE Studio audio workstation with 115+ tests covering:
//! - Multitrack audio editing with track/clip management
//! - Professional mixing with meters, automation, and pan laws
//! - Digital signal processing (EQ, compression, reverb, delay, distortion)
//! - Frame-accurate sync with timecode and pulldown correction
//! - Audio export with multi-channel and loudness normalization
//! - Foley library with time-stretch and pitch-shift

mod audio_editor;
mod decode;
mod dsp;
mod export;
mod foley;
mod mix;
mod mixing;
mod resample;
mod sync;
mod synth;

pub use audio_editor::{AudioClip, AudioEditor, Track};
pub use decode::load;
pub use dsp::{Compressor, Delay, Distortion, EqBand, EqType, Reverb};
pub use export::{AudioExporter, BitDepth, ChannelConfig, ExportConfig, ExportFormat, ExportMetadata, LoudnessTarget};
pub use foley::{FoleyCategory, FoleyLibrary, FoleySound, PitchShift, TimeStretch};
pub use mix::{mix, sample_of_frame, start_sample, Mixed, Span};
pub use mixing::{AutomationCurve, AutomationPoint, LevelMeter, Mixer, MixerFader, PanLaw};
pub use resample::resample;
pub use sync::{AudioSync, FrameRate, Timecode};
pub use synth::generate;

use std::path::{Path, PathBuf};

/// Sample rates a film can be written with.
pub const RATES: [u32; 2] = [44_100, 48_000];

#[derive(Debug)]
pub enum AudioError {
    /// File and reason.
    File(PathBuf, String),
    Invalid(String),
}

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioError::File(path, e) => write!(f, "sound file {}: {e}", path.display()),
            AudioError::Invalid(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for AudioError {}

pub type Result<T> = std::result::Result<T, AudioError>;

/// Left and right of every sample, as the source stores them.
#[derive(Clone, Debug, PartialEq)]
pub enum Samples {
    Float(Vec<[f32; 2]>),
    /// Whole numbers, shifted up to 32 bits: no bit of a file is lost.
    Whole(Vec<[i32; 2]>),
}

/// One sound in memory. A mono sound has the same samples left and right.
#[derive(Clone, Debug, PartialEq)]
pub struct Pcm {
    pub rate: u32,
    pub samples: Samples,
}

impl Pcm {
    pub fn len(&self) -> usize {
        match &self.samples {
            Samples::Float(v) => v.len(),
            Samples::Whole(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Full scale is -1 to 1.
    pub fn at(&self, i: usize) -> [f64; 2] {
        match &self.samples {
            Samples::Float(v) => v[i].map(f64::from),
            Samples::Whole(v) => v[i].map(|s| f64::from(s) / 2_147_483_648.0),
        }
    }
}

/// Samples as 16-bit numbers, the form that WAV and AVI files get.
pub fn to_i16(samples: &[[f32; 2]]) -> Vec<[i16; 2]> {
    // -1 to 1 becomes -32767 to 32767; the cast cannot overflow.
    samples.iter().map(|s| s.map(|v| libm::roundf(v.clamp(-1.0, 1.0) * 32767.0) as i16)).collect()
}

/// Writes a 16-bit stereo WAV file.
pub fn write_wav(path: &Path, rate: u32, samples: &[[i16; 2]]) -> Result<()> {
    let fail = |e: hound::Error| AudioError::File(path.to_path_buf(), e.to_string());
    let spec =
        hound::WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).map_err(fail)?;
    for v in samples.iter().flatten() {
        w.write_sample(*v).map_err(fail)?;
    }
    w.finalize().map_err(fail)
}
