pub mod audio_editor;
pub mod mixing;
pub mod dsp;
pub mod sync;
pub mod export;
pub mod foley;

pub use audio_editor::{Clip, Track, MultitrackEditor, ClipEffect};
pub use mixing::{Mixer, MeterChannel, AutomationPoint, Automation};
pub use dsp::{EQBand, Equalizer, Compressor, Reverb, Delay, DSPChain};
pub use sync::{Timecode, FrameSync, SyncController};
pub use export::{ExportFormat, AudioExporter, ExportConfig};
pub use foley::{SoundLibrary, TimeStretchMode, PitchShift, Foley};
