//! Isolated game execution runtime (`GameRuntime`) for Editor Play/Pause/Resume/Stop Mode
//! and standalone exported games built with RustForge Engine.

pub mod error;
pub mod session;

pub use error::{RuntimeError, RuntimeResult};
pub use session::{
    DEFAULT_PIXELS_PER_METER, GameRuntime, RuntimeInput, RuntimeState, RuntimeStepReport,
};
