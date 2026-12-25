//! Pure-Rust PCM 16-bit WAV sound-effect synthesizer for built-in sample SFX
//! (`jump.wav`, `bounce.wav`, `chime.wav`) so audio playback works out of the box.

use std::path::Path;

use crate::error::{AudioError, AudioResult};

const SAMPLE_RATE: u32 = 44_100;

/// Encodes mono `f32` samples (`-1.0..=1.0`) into a standard 16-bit PCM RIFF/WAVE byte buffer.
#[must_use]
pub fn encode_pcm16_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * 2;

    let mut out = Vec::with_capacity((44 + data_bytes) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");

    // fmt chunk
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // Block align
    out.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample

    // data chunk
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * f32::from(i16::MAX)).round() as i16;
        out.extend_from_slice(&pcm.to_le_bytes());
    }
    out
}

/// Synthesizes a cheerful rising pitch-sweep 2D jump SFX (`.wav` bytes).
#[must_use]
pub fn synth_jump_wav() -> Vec<u8> {
    let duration = 0.22_f32;
    let count = (SAMPLE_RATE as f32 * duration) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let progress = t / duration;
        let freq = 260.0 + progress * 460.0;
        let env = (1.0 - progress).powf(1.5) * (t / 0.01).min(1.0);
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let wave = phase.sin() * 0.7 + (phase * 2.0).sin() * 0.25;
        samples.push(wave * env * 0.45);
    }
    encode_pcm16_wav(&samples, SAMPLE_RATE)
}

/// Synthesizes a punchy elastic 3D sphere bounce SFX (`.wav` bytes).
#[must_use]
pub fn synth_bounce_wav() -> Vec<u8> {
    let duration = 0.18_f32;
    let count = (SAMPLE_RATE as f32 * duration) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let progress = t / duration;
        let freq = 150.0 + (1.0 - progress) * 240.0;
        let env = (1.0 - progress).powf(2.0) * (t / 0.005).min(1.0);
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        samples.push(phase.sin() * env * 0.55);
    }
    encode_pcm16_wav(&samples, SAMPLE_RATE)
}

/// Synthesizes a clean two-note major-fifth save/UI confirmation chime (`.wav` bytes).
#[must_use]
pub fn synth_chime_wav() -> Vec<u8> {
    let duration = 0.34_f32;
    let count = (SAMPLE_RATE as f32 * duration) as usize;
    let mut samples = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let note1 = if t < 0.28 {
            let env = (1.0 - (t / 0.28)).powf(2.0) * (t / 0.008).min(1.0);
            (std::f32::consts::TAU * 523.25 * t).sin() * env * 0.35
        } else {
            0.0
        };
        let note2 = if t >= 0.09 {
            let dt = t - 0.09;
            let env = (1.0 - (dt / 0.25)).clamp(0.0, 1.0).powf(2.0) * (dt / 0.008).min(1.0);
            (std::f32::consts::TAU * 783.99 * dt).sin() * env * 0.35
        } else {
            0.0
        };
        samples.push(note1 + note2);
    }
    encode_pcm16_wav(&samples, SAMPLE_RATE)
}

/// Ensures built-in sample WAV SFX files (`jump.wav`, `bounce.wav`, `chime.wav`)
/// exist inside `audio_dir`, creating them if missing.
///
/// # Errors
///
/// Returns [`AudioError::Io`] if writing any WAV file fails.
pub fn ensure_default_sfx_files(audio_dir: impl AsRef<Path>) -> AudioResult<()> {
    let dir = audio_dir.as_ref();
    std::fs::create_dir_all(dir).map_err(|source| AudioError::Io {
        path: dir.to_path_buf(),
        source,
    })?;

    for (name, bytes_fn) in [
        ("jump.wav", synth_jump_wav as fn() -> Vec<u8>),
        ("bounce.wav", synth_bounce_wav as fn() -> Vec<u8>),
        ("chime.wav", synth_chime_wav as fn() -> Vec<u8>),
    ] {
        let path = dir.join(name);
        if !path.exists() {
            let data = bytes_fn();
            std::fs::write(&path, data).map_err(|source| AudioError::Io { path, source })?;
        }
    }
    Ok(())
}
