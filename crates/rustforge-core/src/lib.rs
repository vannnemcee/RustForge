//! Core types, math re-exports, time system, resource storage, configuration,
//! error handling, and structured logging for RustForge Engine.
//!
//! `rustforge-core` sits at the bottom of the workspace dependency graph and provides
//! shared primitives usable across both 2D and 3D pipelines, the standalone runtime,
//! and the native visual editor.

pub mod config;
pub mod error;
pub mod logging;
pub mod profiler;
pub mod resource;
pub mod time;
pub mod types;

pub use config::{EngineConfig, EngineInfo, LogLevel, WorkspaceMode};
pub use error::{CoreError, CoreResult};
pub use glam::{self, IVec2, Mat3, Mat4, Quat, UVec2, Vec2, Vec3, Vec4};
pub use logging::{
    ConsoleLogEntry, ConsoleLogLevel, clear_console_logs, console_logs, init_logging,
    push_console_log,
};
pub use profiler::{FrameProfiler, FrameSample, ProfilerSummary};
pub use resource::{Handle, ResourcePool, Resources};
pub use time::Time;
pub use types::{Color, Rect, Transform};
