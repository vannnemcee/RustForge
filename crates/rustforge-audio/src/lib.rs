//! Audio playback, sound management, PCM WAV SFX synthesis, and mixing subsystem
//! powered by Kira (`cpal` backend) for RustForge Engine.

pub mod error;
pub mod manager;
pub mod synth;

pub use error::{AudioError, AudioResult};
pub use manager::{AudioEngine, AudioSourceComponent, linear_to_decibels};
pub use synth::{
    encode_pcm16_wav, ensure_default_sfx_files, synth_bounce_wav, synth_chime_wav, synth_jump_wav,
};
