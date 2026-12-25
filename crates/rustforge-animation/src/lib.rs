//! 2D sprite frame animation and 3D skeletal animation playback systems for
//! RustForge Engine.

pub mod skeletal;
pub mod sprite_anim;

pub use skeletal::{AnimationClip3D, Joint, Keyframe, SkeletalAnimator, Skeleton, TransformChannel};
pub use sprite_anim::{PlaybackState, SpriteAnimationClip, SpriteAnimator};
