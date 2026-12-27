//! Video files, written without external programs.
//!
//! * [`avi`]: Motion-JPEG pictures and 16-bit PCM sound,
//! * [`mp4`]: H.264 pictures and AAC-LC sound.

pub mod avi;
mod boxes;
mod h264;
pub mod mp4;

/// Quality of the pictures when nothing else is asked for, 1 to 100.
pub const QUALITY: u8 = 92;
