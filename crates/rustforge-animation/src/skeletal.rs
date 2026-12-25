//! 3D skeletal animation foundation: joint hierarchies, keyframe channels, clip playback,
//! and skinning matrix computation.

use std::collections::HashMap;

use rustforge_core::{Mat4, Quat, Transform, Vec3};
use serde::{Deserialize, Serialize};

use crate::sprite_anim::PlaybackState;

/// A single bone/joint inside a [`Skeleton`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Joint {
    /// Human-readable joint name (e.g., `"Hips"`, `"Spine"`, `"LeftArm"`).
    pub name: String,
    /// Optional index of the parent joint (`None` for root joints).
    pub parent: Option<usize>,
    /// Default local bind-pose [`Transform`].
    pub bind_transform: Transform,
    /// Inverse bind-pose matrix (`bind_global.inverse()`) used for GPU skinning.
    pub inverse_bind_matrix: Mat4,
}

/// Hierarchical 3D skeleton storing ordered joints (parents precede children).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Skeleton {
    /// Ordered list of skeleton joints.
    pub joints: Vec<Joint>,
}

impl Skeleton {
    /// Creates an empty [`Skeleton`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a joint, automatically computing its `inverse_bind_matrix` from parent binds.
    pub fn add_joint(
        &mut self,
        name: impl Into<String>,
        parent: Option<usize>,
        bind_transform: Transform,
    ) -> usize {
        let local_mat = bind_transform.to_mat4();
        let global_mat = match parent.and_then(|p| self.joints.get(p)) {
            Some(parent_joint) => parent_joint.inverse_bind_matrix.inverse() * local_mat,
            None => local_mat,
        };
        let index = self.joints.len();
        self.joints.push(Joint {
            name: name.into(),
            parent,
            bind_transform,
            inverse_bind_matrix: global_mat.inverse(),
        });
        index
    }

    /// Returns the number of joints in this skeleton.
    #[must_use]
    pub fn joint_count(&self) -> usize {
        self.joints.len()
    }

    /// Computes global model-space transforms for each joint from `local_poses`.
    #[must_use]
    pub fn compute_global_matrices(&self, local_poses: &[Transform]) -> Vec<Mat4> {
        let mut globals = Vec::with_capacity(self.joints.len());
        for (idx, joint) in self.joints.iter().enumerate() {
            let local = local_poses
                .get(idx)
                .copied()
                .unwrap_or(joint.bind_transform)
                .to_mat4();
            let global = match joint.parent.and_then(|p| globals.get(p).copied()) {
                Some(parent_global) => parent_global * local,
                None => local,
            };
            globals.push(global);
        }
        globals
    }

    /// Computes GPU skinning palette matrices (`global_joint * inverse_bind_matrix`).
    #[must_use]
    pub fn compute_skinning_matrices(&self, local_poses: &[Transform]) -> Vec<Mat4> {
        let globals = self.compute_global_matrices(local_poses);
        globals
            .into_iter()
            .zip(&self.joints)
            .map(|(global, joint)| global * joint.inverse_bind_matrix)
            .collect()
    }
}

/// Time-stamped animation keyframe value.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Keyframe<T> {
    /// Timestamp in seconds from the start of the clip.
    pub time: f32,
    /// Keyframe value at `time`.
    pub value: T,
}

impl<T> Keyframe<T> {
    /// Creates a new [`Keyframe`].
    #[must_use]
    pub const fn new(time: f32, value: T) -> Self {
        Self { time, value }
    }
}

/// Animated translation, rotation, and scale curves targeting a single skeleton joint.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TransformChannel {
    /// Index of the target joint inside [`Skeleton::joints`].
    pub joint_index: usize,
    /// Translation keyframes ordered by ascending `time`.
    pub translations: Vec<Keyframe<Vec3>>,
    /// Rotation keyframes ordered by ascending `time` (interpolated via `Quat::slerp`).
    pub rotations: Vec<Keyframe<Quat>>,
    /// Scale keyframes ordered by ascending `time`.
    pub scales: Vec<Keyframe<Vec3>>,
}

impl TransformChannel {
    /// Evaluates this channel at `time` seconds, falling back to `bind` for empty tracks.
    #[must_use]
    pub fn sample(&self, time: f32, bind: Transform) -> Transform {
        let translation =
            sample_vec3(&self.translations, time).unwrap_or(bind.translation);
        let rotation = sample_quat(&self.rotations, time).unwrap_or(bind.rotation);
        let scale = sample_vec3(&self.scales, time).unwrap_or(bind.scale);
        Transform {
            translation,
            rotation,
            scale,
        }
    }
}

/// Named 3D skeletal animation clip containing joint [`TransformChannel`] curves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimationClip3D {
    /// Unique clip name (e.g., `"Idle"`, `"Walk"`, `"Run"`).
    pub name: String,
    /// Total clip duration in seconds.
    pub duration: f32,
    /// Whether playback wraps back to `0.0` at `duration`.
    pub looping: bool,
    /// Animated joint channels.
    pub channels: Vec<TransformChannel>,
}

impl AnimationClip3D {
    /// Creates a new [`AnimationClip3D`].
    #[must_use]
    pub fn new(name: impl Into<String>, duration: f32, looping: bool) -> Self {
        Self {
            name: name.into(),
            duration: duration.max(0.001),
            looping,
            channels: Vec::new(),
        }
    }

    /// Samples local poses for all joints of `skeleton` at `time` seconds.
    #[must_use]
    pub fn sample_poses(&self, skeleton: &Skeleton, time: f32) -> Vec<Transform> {
        let mut poses: Vec<Transform> = skeleton.joints.iter().map(|j| j.bind_transform).collect();
        for channel in &self.channels {
            if let Some(joint) = skeleton.joints.get(channel.joint_index) {
                poses[channel.joint_index] = channel.sample(time, joint.bind_transform);
            }
        }
        poses
    }
}

/// Manages 3D skeletal animation clip playback and produces joint pose/skinning matrices.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkeletalAnimator {
    clips: HashMap<String, AnimationClip3D>,
    active_clip: Option<String>,
    playback: PlaybackState,
    speed: f32,
    current_time: f32,
}

impl SkeletalAnimator {
    /// Creates an empty [`SkeletalAnimator`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            clips: HashMap::new(),
            active_clip: None,
            playback: PlaybackState::Stopped,
            speed: 1.0,
            current_time: 0.0,
        }
    }

    /// Registers a 3D animation clip (auto-playing it if no clip is currently active).
    pub fn add_clip(&mut self, clip: AnimationClip3D) {
        let name = clip.name.clone();
        self.clips.insert(name.clone(), clip);
        if self.active_clip.is_none() {
            self.active_clip = Some(name);
            self.playback = PlaybackState::Playing;
            self.current_time = 0.0;
        }
    }

    /// Starts playing the named clip (returns `false` if not found).
    pub fn play(&mut self, clip_name: &str) -> bool {
        if !self.clips.contains_key(clip_name) {
            return false;
        }
        if self.active_clip.as_deref() != Some(clip_name) {
            self.active_clip = Some(clip_name.to_owned());
            self.current_time = 0.0;
        }
        self.playback = PlaybackState::Playing;
        true
    }

    /// Pauses playback at the current timestamp.
    pub fn pause(&mut self) {
        if self.playback == PlaybackState::Playing {
            self.playback = PlaybackState::Paused;
        }
    }

    /// Resumes a paused or stopped clip at the current timestamp.
    pub fn resume(&mut self) {
        if self.active_clip.is_some() {
            self.playback = PlaybackState::Playing;
        }
    }

    /// Stops playback and rewinds to `0.0`.
    pub fn stop(&mut self) {
        self.playback = PlaybackState::Stopped;
        self.current_time = 0.0;
    }

    /// Sets playback speed multiplier (`>= 0.0`).
    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed.max(0.0);
    }

    /// Returns the current playback speed multiplier.
    #[must_use]
    pub const fn speed(&self) -> f32 {
        self.speed
    }

    /// Returns a sorted list of all registered 3D clip names.
    #[must_use]
    pub fn clip_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.clips.keys().cloned().collect();
        names.sort();
        names
    }

    /// Returns the currently selected clip name, if any.
    #[must_use]
    pub fn active_clip_name(&self) -> Option<&str> {
        self.active_clip.as_deref()
    }

    /// Returns a reference to the currently active [`AnimationClip3D`], if any.
    #[must_use]
    pub fn active_clip(&self) -> Option<&AnimationClip3D> {
        self.active_clip
            .as_deref()
            .and_then(|name| self.clips.get(name))
    }

    /// Returns a mutable reference to the active [`AnimationClip3D`] for live editor editing.
    pub fn active_clip_mut(&mut self) -> Option<&mut AnimationClip3D> {
        let name = self.active_clip.clone()?;
        self.clips.get_mut(&name)
    }

    /// Scrubs the active clip playback timestamp (clamped to `0.0..=duration`).
    pub fn set_current_time(&mut self, time: f32) {
        let max_t = self.active_clip().map_or(0.0, |c| c.duration);
        self.current_time = time.clamp(0.0, max_t);
    }

    /// Returns the current playback timestamp in seconds.
    #[must_use]
    pub const fn current_time(&self) -> f32 {
        self.current_time
    }

    /// Returns the current [`PlaybackState`].
    #[must_use]
    pub const fn playback_state(&self) -> PlaybackState {
        self.playback
    }

    /// Advances playback time by `dt` seconds.
    pub fn tick(&mut self, dt: f32) {
        if self.playback != PlaybackState::Playing || dt <= 0.0 || self.speed <= 0.0 {
            return;
        }
        let Some(name) = self.active_clip.as_deref() else {
            return;
        };
        let Some(clip) = self.clips.get(name) else {
            return;
        };

        self.current_time += dt * self.speed;
        if self.current_time >= clip.duration {
            if clip.looping {
                self.current_time %= clip.duration;
            } else {
                self.current_time = clip.duration;
                self.playback = PlaybackState::Stopped;
            }
        }
    }

    /// Samples local joint transforms for `skeleton` at the current playback time.
    #[must_use]
    pub fn sample_local_poses(&self, skeleton: &Skeleton) -> Vec<Transform> {
        let Some(clip) = self.active_clip.as_deref().and_then(|n| self.clips.get(n)) else {
            return skeleton.joints.iter().map(|j| j.bind_transform).collect();
        };
        clip.sample_poses(skeleton, self.current_time)
    }

    /// Computes final GPU skinning matrices for `skeleton` at the current playback time.
    #[must_use]
    pub fn sample_skinning_matrices(&self, skeleton: &Skeleton) -> Vec<Mat4> {
        let poses = self.sample_local_poses(skeleton);
        skeleton.compute_skinning_matrices(&poses)
    }
}

fn sample_vec3(keys: &[Keyframe<Vec3>], time: f32) -> Option<Vec3> {
    if keys.is_empty() {
        return None;
    }
    if keys.len() == 1 || time <= keys[0].time {
        return Some(keys[0].value);
    }
    for pair in keys.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if time <= b.time {
            let span = (b.time - a.time).max(1e-6);
            let t = ((time - a.time) / span).clamp(0.0, 1.0);
            return Some(a.value.lerp(b.value, t));
        }
    }
    Some(keys[keys.len() - 1].value)
}

fn sample_quat(keys: &[Keyframe<Quat>], time: f32) -> Option<Quat> {
    if keys.is_empty() {
        return None;
    }
    if keys.len() == 1 || time <= keys[0].time {
        return Some(keys[0].value.normalize());
    }
    for pair in keys.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if time <= b.time {
            let span = (b.time - a.time).max(1e-6);
            let t = ((time - a.time) / span).clamp(0.0, 1.0);
            return Some(a.value.normalize().slerp(b.value.normalize(), t));
        }
    }
    Some(keys[keys.len() - 1].value.normalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_pose_skinning_matrices_are_identity_and_clip_animates_child_joint() {
        let mut skeleton = Skeleton::new();
        let root = skeleton.add_joint("Root", None, Transform::from_xyz(0.0, 1.0, 0.0));
        let arm = skeleton.add_joint("Arm", Some(root), Transform::from_xyz(1.0, 0.0, 0.0));

        // Bind pose skinning matrices must be identity.
        let bind_poses: Vec<Transform> = skeleton.joints.iter().map(|j| j.bind_transform).collect();
        let bind_skin = skeleton.compute_skinning_matrices(&bind_poses);
        assert_eq!(bind_skin.len(), 2);
        assert!((bind_skin[0].col(3) - Mat4::IDENTITY.col(3)).length() < 1e-4);
        assert!((bind_skin[1].col(3) - Mat4::IDENTITY.col(3)).length() < 1e-4);

        // Animate arm lifting +2 along Y over 1.0 second.
        let mut clip = AnimationClip3D::new("Wave", 1.0, true);
        clip.channels.push(TransformChannel {
            joint_index: arm,
            translations: vec![
                Keyframe::new(0.0, Vec3::new(1.0, 0.0, 0.0)),
                Keyframe::new(1.0, Vec3::new(1.0, 2.0, 0.0)),
            ],
            rotations: vec![
                Keyframe::new(0.0, Quat::IDENTITY),
                Keyframe::new(1.0, Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            ],
            scales: Vec::new(),
        });

        let mut animator = SkeletalAnimator::new();
        animator.add_clip(clip);
        animator.tick(0.5);

        let poses = animator.sample_local_poses(&skeleton);
        assert!((poses[arm].translation - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-4);

        let skin = animator.sample_skinning_matrices(&skeleton);
        assert!(skin[arm].is_finite());
    }
}
