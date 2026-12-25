//! Kira-powered [`AudioEngine`] with sound caching, master volume/mute controls,
//! playback lifecycle management, and ECS [`AudioSourceComponent`].

use std::collections::HashMap;
use std::path::Path;

use kira::backend::cpal::CpalBackend;
use kira::sound::PlaybackState;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, Tween};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::error::{AudioError, AudioResult};

/// Converts linear amplitude (`0.0..=1.0`) to Kira [`Decibels`].
#[must_use]
pub fn linear_to_decibels(volume: f32) -> Decibels {
    let clamped = volume.clamp(0.0, 2.0);
    if clamped <= 0.0005 {
        Decibels::SILENCE
    } else {
        Decibels(20.0 * clamped.log10())
    }
}

/// Serializable ECS component describing an audio clip attached to a GameObject.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioSourceComponent {
    /// Relative path to an audio asset (`.wav`, `.ogg`, `.mp3`, `.flac`).
    pub clip_path: String,
    /// Per-source linear volume multiplier (`0.0..=1.0`).
    pub volume: f32,
    /// Whether this sound loops continuously when played.
    pub looping: bool,
    /// Whether this source starts playing automatically when Play Mode begins.
    pub play_on_start: bool,
}

impl Default for AudioSourceComponent {
    fn default() -> Self {
        Self {
            clip_path: "assets/audio/chime.wav".to_owned(),
            volume: 0.75,
            looping: false,
            play_on_start: false,
        }
    }
}

/// Runtime audio playback and clip caching engine powered by Kira (`cpal` backend).
///
/// Automatically falls back to a safe silent/headless state if no OS audio output device
/// is available (for example, in headless test containers).
pub struct AudioEngine {
    manager: Option<AudioManager<CpalBackend>>,
    clips: HashMap<String, StaticSoundData>,
    active_handles: Vec<StaticSoundHandle>,
    master_volume: f32,
    muted: bool,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    /// Initializes a live Kira [`AudioEngine`] using the OS default audio output device.
    ///
    /// If no output device is available, logs a warning and starts in safe headless mode.
    #[must_use]
    pub fn new() -> Self {
        match AudioManager::<CpalBackend>::new(AudioManagerSettings::default()) {
            Ok(manager) => {
                info!("Initialized Kira audio backend (CPAL)");
                Self {
                    manager: Some(manager),
                    clips: HashMap::new(),
                    active_handles: Vec::new(),
                    master_volume: 0.8,
                    muted: false,
                }
            }
            Err(err) => {
                warn!("Audio device unavailable; starting AudioEngine in silent mode: {err}");
                Self::new_headless()
            }
        }
    }

    /// Creates a silent/headless [`AudioEngine`] for deterministic unit tests.
    #[must_use]
    pub fn new_headless() -> Self {
        Self {
            manager: None,
            clips: HashMap::new(),
            active_handles: Vec::new(),
            master_volume: 0.8,
            muted: false,
        }
    }

    /// Returns `true` if a live hardware audio output backend is active.
    #[must_use]
    pub fn is_available(&self) -> bool {
        self.manager.is_some()
    }

    /// Loads and caches an audio file (`.wav`, `.ogg`, `.mp3`, `.flac`) under `key`.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::LoadSound`] if the file cannot be opened or decoded.
    pub fn load_clip(&mut self, key: impl Into<String>, path: impl AsRef<Path>) -> AudioResult<()> {
        let key = key.into();
        if self.clips.contains_key(&key) {
            return Ok(());
        }
        let path_ref = path.as_ref();
        let data = StaticSoundData::from_file(path_ref).map_err(|err| AudioError::LoadSound {
            path: path_ref.to_path_buf(),
            message: err.to_string(),
        })?;
        self.clips.insert(key, data);
        Ok(())
    }

    /// Plays a previously loaded clip by `key` with linear `volume` (`0.0..=1.0`) and `looping`.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::ClipNotFound`] or [`AudioError::PlaySound`].
    pub fn play_clip(&mut self, key: &str, volume: f32, looping: bool) -> AudioResult<()> {
        self.prune_stopped();
        let data = self
            .clips
            .get(key)
            .cloned()
            .ok_or_else(|| AudioError::ClipNotFound(key.to_owned()))?;

        let Some(manager) = self.manager.as_mut() else {
            return Ok(());
        };

        let mut sound = data.volume(linear_to_decibels(volume));
        if looping {
            sound = sound.loop_region(..);
        }

        let handle = manager.play(sound).map_err(|err| AudioError::PlaySound {
            clip: key.to_owned(),
            message: err.to_string(),
        })?;
        self.active_handles.push(handle);
        Ok(())
    }

    /// Auto-loads (if not cached) and plays an audio file directly from `path`.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError`] if decoding or playback fails.
    pub fn play_file(
        &mut self,
        path: impl AsRef<Path>,
        volume: f32,
        looping: bool,
    ) -> AudioResult<()> {
        let path_ref = path.as_ref();
        let key = path_ref.to_string_lossy().replace('\\', "/");
        self.load_clip(key.clone(), path_ref)?;
        self.play_clip(&key, volume, looping)
    }

    /// Pauses all currently playing sounds.
    pub fn pause_all(&mut self) {
        for handle in &mut self.active_handles {
            handle.pause(Tween::default());
        }
    }

    /// Resumes all paused sounds.
    pub fn resume_all(&mut self) {
        for handle in &mut self.active_handles {
            handle.resume(Tween::default());
        }
    }

    /// Stops all active sounds immediately.
    pub fn stop_all(&mut self) {
        for handle in &mut self.active_handles {
            handle.stop(Tween::default());
        }
        self.active_handles.clear();
    }

    /// Sets the master output volume (`0.0..=1.0`).
    pub fn set_master_volume(&mut self, volume: f32) {
        self.master_volume = volume.clamp(0.0, 1.0);
        self.apply_master_gain();
    }

    /// Returns the current linear master volume (`0.0..=1.0`).
    #[must_use]
    pub const fn master_volume(&self) -> f32 {
        self.master_volume
    }

    /// Mutes or unmutes master audio output without losing the configured volume level.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        self.apply_master_gain();
    }

    /// Returns `true` when master audio output is muted.
    #[must_use]
    pub const fn is_muted(&self) -> bool {
        self.muted
    }

    /// Returns the number of decoded clips cached in memory.
    #[must_use]
    pub fn loaded_clip_count(&self) -> usize {
        self.clips.len()
    }

    /// Returns the number of currently active (non-stopped) sound voices.
    #[must_use]
    pub fn active_sound_count(&mut self) -> usize {
        self.prune_stopped();
        self.active_handles.len()
    }

    fn apply_master_gain(&mut self) {
        let effective = if self.muted { 0.0 } else { self.master_volume };
        if let Some(manager) = self.manager.as_mut() {
            manager
                .main_track()
                .set_volume(linear_to_decibels(effective), Tween::default());
        }
    }

    fn prune_stopped(&mut self) {
        self.active_handles
            .retain(|h| h.state() != PlaybackState::Stopped);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::ensure_default_sfx_files;

    #[test]
    fn synthesizes_and_decodes_default_wav_sfx_through_kira() {
        let temp_dir = std::env::temp_dir().join("rustforge_audio_sfx_test");
        let _ = std::fs::remove_dir_all(&temp_dir);
        ensure_default_sfx_files(&temp_dir).expect("generate default wav files");

        let mut engine = AudioEngine::new_headless();
        engine
            .load_clip("jump", temp_dir.join("jump.wav"))
            .expect("decode jump.wav");
        engine
            .load_clip("bounce", temp_dir.join("bounce.wav"))
            .expect("decode bounce.wav");
        engine
            .load_clip("chime", temp_dir.join("chime.wav"))
            .expect("decode chime.wav");

        assert_eq!(engine.loaded_clip_count(), 3);
        assert!(engine.play_clip("jump", 0.8, false).is_ok());
        assert!(engine.play_clip("missing", 1.0, false).is_err());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn clamps_master_volume_and_toggles_mute() {
        let mut engine = AudioEngine::new_headless();
        engine.set_master_volume(1.5);
        assert!((engine.master_volume() - 1.0).abs() < 1e-6);

        engine.set_master_volume(-0.4);
        assert!((engine.master_volume() - 0.0).abs() < 1e-6);

        engine.set_muted(true);
        assert!(engine.is_muted());
        assert_eq!(linear_to_decibels(0.0), Decibels::SILENCE);
    }
}
