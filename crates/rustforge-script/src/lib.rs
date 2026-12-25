//! Embedded GDScript/Unity-inspired **ForgeScript (`.rf`)** game scripting language
//! for RustForge Engine.
//!
//! Features:
//! - Clean syntax with `export var` inspector-editable properties, `fn on_start()`,
//!   `fn on_update(dt)`, `let` local variables, `if`/`else`, `while`, and expressions.
//! - Zero `unsafe`, zero external runtime dependencies, and deterministic execution step limits.
//! - Built-in game engine API (`self.x/y/z/rot_x/rot_y/rot_z/scale_x/scale_y/scale_z/name`,
//!   `is_key_down`, `is_key_just_pressed`, `input_axis`, `move_by`, `rotate_y`, `play_sound`,
//!   `jump_2d`, `bounce_3d`, `log`, `warn`, `time`, and math helpers).

pub mod analysis;
pub mod ast;
pub mod lexer;
pub mod parser;
pub mod templates;
pub mod vm;

pub use analysis::{
    ApiSymbol, BUILTIN_FUNCTIONS, CompletionItem, CompletionKind, DiagnosticSeverity,
    KEYWORDS, SELF_PROPERTIES, ScriptAnalysis, ScriptDiagnostic, analyze_script, complete_at,
};
pub use ast::{ExportDecl, ScriptError, ScriptProgram, ScriptResult, ScriptValue};
pub use parser::parse_script;
pub use templates::{ScriptPreset, script_preset_source};
pub use vm::{
    EntityScriptState, ScriptCommand, ScriptExecutionReport, ScriptHostView, ScriptInstance,
};
