//! 2D sprite frame animation clips, playback control, and named state management.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Current playback status of a [`SpriteAnimator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlaybackState {
    /// Actively advancing frames over time.
    #[default]
    Playing,
    /// Frozen on the current frame, preserving playback timer.
    Paused,
    /// Stopped and reset to frame `0`.
    Stopped,
}

/// Ordered sequence of sprite-sheet tile indices with playback rate and loop setting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpriteAnimationClip {
    /// Unique state/clip name (e.g., `"idle"`, `"run"`, `"jump"`).
    pub name: String,
    /// Ordered sprite-sheet frame indices.
    pub frames: Vec<usize>,
    /// Playback speed in frames per second (`> 0.0`).
    pub fps: f32,
    /// Whether the clip loops back to frame `0` after the final frame.
    pub looping: bool,
}

impl SpriteAnimationClip {
    /// Creates a new [`SpriteAnimationClip`].
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        frames: Vec<usize>,
        fps: f32,
        looping: bool,
    ) -> Self {
        Self {
            name: name.into(),
            frames,
            fps: fps.max(0.1),
            looping,
        }
    }

    /// Returns the duration of a single frame in seconds.
    #[must_use]
    pub fn frame_duration(&self) -> f32 {
        1.0 / self.fps.max(0.1)
    }
}

/// ECS component managing named 2D sprite animation states, playback speed, looping,
/// and per-frame tile index updates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpriteAnimator {
    clips: HashMap<String, SpriteAnimationClip>,
    active_state: Option<String>,
    playback: PlaybackState,
    speed: f32,
    frame_cursor: usize,
    elapsed_in_frame: f32,
}

impl Default for SpriteAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl SpriteAnimator {
    /// Creates an empty [`SpriteAnimator`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            clips: HashMap::new(),
            active_state: None,
            playback: PlaybackState::Stopped,
            speed: 1.0,
            frame_cursor: 0,
            elapsed_in_frame: 0.0,
        }
    }

    /// Registers an animation clip. If no state is active yet, activates and plays it.
    pub fn add_clip(&mut self, clip: SpriteAnimationClip) {
        let name = clip.name.clone();
        self.clips.insert(name.clone(), clip);
        if self.active_state.is_none() {
            self.active_state = Some(name);
            self.playback = PlaybackState::Playing;
            self.frame_cursor = 0;
            self.elapsed_in_frame = 0.0;
        }
    }

    /// Transitions to named state `state` and starts playing.
    ///
    /// If already playing `state`, keeps current playback cursor. Returns `false` if no
    /// clip named `state` exists.
    pub fn play(&mut self, state: &str) -> bool {
        if !self.clips.contains_key(state) {
            return false;
        }
        if self.active_state.as_deref() != Some(state) {
            self.active_state = Some(state.to_owned());
            self.frame_cursor = 0;
            self.elapsed_in_frame = 0.0;
        }
        self.playback = PlaybackState::Playing;
        true
    }

    /// Pauses playback without losing the current frame position.
    pub fn pause(&mut self) {
        if self.playback == PlaybackState::Playing {
            self.playback = PlaybackState::Paused;
        }
    }

    /// Resumes a paused animation.
    pub fn resume(&mut self) {
        if self.active_state.is_some() {
            self.playback = PlaybackState::Playing;
        }
    }

    /// Stops playback and resets to frame `0`.
    pub fn stop(&mut self) {
        self.playback = PlaybackState::Stopped;
        self.frame_cursor = 0;
        self.elapsed_in_frame = 0.0;
    }

    /// Sets playback speed multiplier (`1.0` = normal, `2.0` = double speed, clamped `>= 0.0`).
    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed.max(0.0);
    }

    /// Returns the current playback speed multiplier.
    #[must_use]
    pub const fn speed(&self) -> f32 {
        self.speed
    }

    /// Returns the active state name, if any.
    #[must_use]
    pub fn active_state(&self) -> Option<&str> {
        self.active_state.as_deref()
    }

    /// Returns a sorted list of all registered clip/state names.
    #[must_use]
    pub fn clip_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.clips.keys().cloned().collect();
        names.sort();
        names
    }

    /// Returns an immutable reference to the currently active clip, if any.
    #[must_use]
    pub fn active_clip(&self) -> Option<&SpriteAnimationClip> {
        self.active_state
            .as_deref()
            .and_then(|name| self.clips.get(name))
    }

    /// Returns a mutable reference to the currently active clip for live editor editing.
    pub fn active_clip_mut(&mut self) -> Option<&mut SpriteAnimationClip> {
        let name = self.active_state.clone()?;
        self.clips.get_mut(&name)
    }

    /// Returns the current frame cursor index within the active clip.
    #[must_use]
    pub const fn frame_cursor(&self) -> usize {
        self.frame_cursor
    }

    /// Scrubs the animation cursor to a specific frame index within the active clip.
    pub fn set_frame_cursor(&mut self, frame: usize) {
        if let Some(clip) = self.active_clip() {
            if !clip.frames.is_empty() {
                self.frame_cursor = frame.min(clip.frames.len() - 1);
                self.elapsed_in_frame = 0.0;
            }
        }
    }

    /// Returns the current [`PlaybackState`].
    #[must_use]
    pub const fn playback_state(&self) -> PlaybackState {
        self.playback
    }

    /// Returns the sprite-sheet tile index for the active frame, if a non-empty clip is selected.
    #[must_use]
    pub fn current_tile_index(&self) -> Option<usize> {
        let state = self.active_state.as_deref()?;
        let clip = self.clips.get(state)?;
        if clip.frames.is_empty() {
            return None;
        }
        let idx = self.frame_cursor.min(clip.frames.len() - 1);
        Some(clip.frames[idx])
    }

    /// Advances the animator by `dt` seconds and returns the current sprite-sheet tile index.
    pub fn tick(&mut self, dt: f32) -> Option<usize> {
        let state = self.active_state.as_deref()?;
        let clip = self.clips.get(state)?;
        if clip.frames.is_empty() {
            return None;
        }

        if self.playback == PlaybackState::Playing && dt > 0.0 && self.speed > 0.0 {
            let frame_dur = clip.frame_duration();
            self.elapsed_in_frame += dt * self.speed;

            while self.elapsed_in_frame >= frame_dur {
                self.elapsed_in_frame -= frame_dur;
                if self.frame_cursor + 1 < clip.frames.len() {
                    self.frame_cursor += 1;
                } else if clip.looping {
                    self.frame_cursor = 0;
                } else {
                    self.frame_cursor = clip.frames.len() - 1;
                    self.elapsed_in_frame = 0.0;
                    self.playback = PlaybackState::Stopped;
                    break;
                }
            }
        }

        let idx = self.frame_cursor.min(clip.frames.len() - 1);
        Some(clip.frames[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loops_frames_and_respects_speed_multiplier() {
        let mut anim = SpriteAnimator::new();
        anim.add_clip(SpriteAnimationClip::new("cycle", vec![0, 1, 2, 3], 4.0, true));
        assert_eq!(anim.current_tile_index(), Some(0));

        // At 4 fps, each frame is 0.25s
        assert_eq!(anim.tick(0.26), Some(1));
        assert_eq!(anim.tick(0.25), Some(2));

        // Double speed: 0.25s advances 2 frames -> 2 -> 3 -> wraps to 0
        anim.set_speed(2.0);
        assert_eq!(anim.tick(0.25), Some(0));
    }

    #[test]
    fn non_looping_clip_stops_on_final_frame_and_state_switches_reset() {
        let mut anim = SpriteAnimator::new();
        anim.add_clip(SpriteAnimationClip::new("oneshot", vec![10, 11], 2.0, false));
        anim.add_clip(SpriteAnimationClip::new("idle", vec![0, 1], 2.0, true));

        assert_eq!(anim.tick(0.6), Some(11));
        assert_eq!(anim.tick(0.6), Some(11));
        assert_eq!(anim.playback_state(), PlaybackState::Stopped);

        assert!(anim.play("idle"));
        assert_eq!(anim.active_state(), Some("idle"));
        assert_eq!(anim.current_tile_index(), Some(0));
        assert_eq!(anim.playback_state(), PlaybackState::Playing);
    }
}
