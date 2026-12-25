//! Safe, step-bounded ForgeScript tree-walk VM and game engine host bridge.

use std::collections::HashMap;

use rustforge_core::{Quat, Transform, Vec3};
use rustforge_input::{InputState, KeyCode};

use crate::ast::{
    BinaryOp, Expr, ScriptError, ScriptProgram, ScriptResult, ScriptValue, Stmt, UnaryOp,
};
use crate::parser::parse_script;

const MAX_STEPS_PER_CALL: usize = 50_000;

/// Mutable entity transform and metadata view exposed as `self.*` inside a ForgeScript.
#[derive(Debug, Clone)]
pub struct EntityScriptState {
    /// Display name of the entity (`self.name`).
    pub name: String,
    /// Entity local position (`self.x`, `self.y`, `self.z`).
    pub position: Vec3,
    /// Entity Euler rotation in radians (`self.rot_x`, `self.rot_y`, `self.rot_z`).
    pub rotation_euler: Vec3,
    /// Entity local scale (`self.scale_x`, `self.scale_y`, `self.scale_z`).
    pub scale: Vec3,
    /// Whether the script mutated the entity transform during this call.
    pub transform_dirty: bool,
}

impl EntityScriptState {
    /// Builds an [`EntityScriptState`] from an entity name and its current [`Transform`].
    #[must_use]
    pub fn from_transform(name: impl Into<String>, transform: Transform) -> Self {
        let euler_deg = transform.euler_degrees();
        Self {
            name: name.into(),
            position: transform.translation,
            rotation_euler: Vec3::new(
                euler_deg.x.to_radians(),
                euler_deg.y.to_radians(),
                euler_deg.z.to_radians(),
            ),
            scale: transform.scale,
            transform_dirty: false,
        }
    }

    /// Converts the mutated state back into a [`Transform`].
    #[must_use]
    pub fn to_transform(&self) -> Transform {
        let rot = Quat::from_euler(
            rustforge_core::glam::EulerRot::YXZ,
            self.rotation_euler.y,
            self.rotation_euler.x,
            self.rotation_euler.z,
        );
        Transform {
            translation: self.position,
            rotation: rot,
            scale: self.scale,
        }
    }
}

/// Side-effect commands emitted by scripts for the runtime/editor host to execute.
#[derive(Debug, Clone, PartialEq)]
pub enum ScriptCommand {
    /// Print an info message to the RustForge Console.
    Log(String),
    /// Print a warning message to the RustForge Console.
    Warn(String),
    /// Play an audio asset file (`.wav`/`.ogg`/`.mp3`/`.flac`) via Kira.
    PlaySound {
        /// Asset path relative to project/workspace root.
        path: String,
        /// Linear volume (`0.0..=1.0`).
        volume: f32,
    },
    /// Apply a 2D physics jump impulse to the 2D character body.
    Jump2D(f32),
    /// Apply a 3D physics bounce impulse to the 3D dynamic ball.
    Bounce3D,
}

/// Read-only per-frame host environment passed into script calls.
#[derive(Debug, Clone, Copy)]
pub struct ScriptHostView<'a> {
    /// Current keyboard/mouse input state.
    pub input: &'a InputState,
    /// Total elapsed runtime seconds since Play started.
    pub elapsed_seconds: f32,
}

/// Aggregated output returned after calling `on_start` or `on_update` on a [`ScriptInstance`].
#[derive(Debug, Default, Clone)]
pub struct ScriptExecutionReport {
    /// Commands emitted during the call (logs, warnings, sounds, physics impulses).
    pub commands: Vec<ScriptCommand>,
}

/// Compiled, stateful ForgeScript instance bound to a single ECS entity during Play Mode.
#[derive(Debug, Clone)]
pub struct ScriptInstance {
    program: ScriptProgram,
    globals: HashMap<String, ScriptValue>,
    started: bool,
}

impl ScriptInstance {
    /// Parses `source` and initializes exported variables with optional inspector overrides.
    ///
    /// # Errors
    ///
    /// Returns [`ScriptError`] if parsing fails.
    pub fn from_source(
        source: &str,
        overrides: &HashMap<String, f32>,
    ) -> ScriptResult<Self> {
        let program = parse_script(source)?;
        let mut globals = HashMap::new();
        for decl in &program.exports {
            let value = if let Some(&ov) = overrides.get(&decl.name) {
                ScriptValue::Number(f64::from(ov))
            } else {
                decl.default_value.clone()
            };
            globals.insert(decl.name.clone(), value);
        }
        Ok(Self {
            program,
            globals,
            started: false,
        })
    }

    /// Returns a reference to the parsed [`ScriptProgram`].
    #[must_use]
    pub const fn program(&self) -> &ScriptProgram {
        &self.program
    }

    /// Invokes `fn on_start()` once if declared in the script.
    ///
    /// # Errors
    ///
    /// Returns [`ScriptError`] on runtime failure or step limit exceeded.
    pub fn call_on_start(
        &mut self,
        entity: &mut EntityScriptState,
        host: ScriptHostView<'_>,
    ) -> ScriptResult<ScriptExecutionReport> {
        if self.started {
            return Ok(ScriptExecutionReport::default());
        }
        self.started = true;
        if self.program.find_function("on_start").is_none() {
            return Ok(ScriptExecutionReport::default());
        }
        self.call_function("on_start", &[], entity, host)
    }

    /// Invokes `fn on_update(dt)` if declared in the script.
    ///
    /// # Errors
    ///
    /// Returns [`ScriptError`] on runtime failure or step limit exceeded.
    pub fn call_on_update(
        &mut self,
        dt: f32,
        entity: &mut EntityScriptState,
        host: ScriptHostView<'_>,
    ) -> ScriptResult<ScriptExecutionReport> {
        if self.program.find_function("on_update").is_none() {
            return Ok(ScriptExecutionReport::default());
        }
        self.call_function(
            "on_update",
            &[ScriptValue::Number(f64::from(dt))],
            entity,
            host,
        )
    }

    fn call_function(
        &mut self,
        name: &str,
        args: &[ScriptValue],
        entity: &mut EntityScriptState,
        host: ScriptHostView<'_>,
    ) -> ScriptResult<ScriptExecutionReport> {
        let mut report = ScriptExecutionReport::default();
        let mut steps = 0usize;
        let _ = self.eval_user_fn(name, args, entity, host, &mut report, &mut steps, 1)?;
        Ok(report)
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_user_fn(
        &mut self,
        name: &str,
        args: &[ScriptValue],
        entity: &mut EntityScriptState,
        host: ScriptHostView<'_>,
        report: &mut ScriptExecutionReport,
        steps: &mut usize,
        call_line: usize,
    ) -> ScriptResult<ScriptValue> {
        let Some(func) = self.program.find_function(name).cloned() else {
            return Err(ScriptError::Runtime {
                line: call_line,
                message: format!("undefined function '{name}'"),
            });
        };

        let mut locals: HashMap<String, ScriptValue> = HashMap::new();
        for (idx, param) in func.params.iter().enumerate() {
            let val = args.get(idx).cloned().unwrap_or(ScriptValue::Null);
            locals.insert(param.clone(), val);
        }

        match self.exec_block(&func.body, &mut locals, entity, host, report, steps)? {
            ControlFlow::Continue => Ok(ScriptValue::Null),
            ControlFlow::Return(val) => Ok(val),
        }
    }

    fn exec_block(
        &mut self,
        stmts: &[Stmt],
        locals: &mut HashMap<String, ScriptValue>,
        entity: &mut EntityScriptState,
        host: ScriptHostView<'_>,
        report: &mut ScriptExecutionReport,
        steps: &mut usize,
    ) -> ScriptResult<ControlFlow> {
        for stmt in stmts {
            *steps += 1;
            if *steps > MAX_STEPS_PER_CALL {
                return Err(ScriptError::StepLimitExceeded {
                    limit: MAX_STEPS_PER_CALL,
                });
            }
            match stmt {
                Stmt::Let { name, value, .. } => {
                    let val = self.eval_expr(value, locals, entity, host, report, steps)?;
                    locals.insert(name.clone(), val);
                }
                Stmt::Assign { name, value, line } => {
                    let val = self.eval_expr(value, locals, entity, host, report, steps)?;
                    if let Some(slot) = locals.get_mut(name) {
                        *slot = val;
                    } else if let Some(slot) = self.globals.get_mut(name) {
                        *slot = val;
                    } else {
                        return Err(ScriptError::Runtime {
                            line: *line,
                            message: format!("undefined variable '{name}' (declare with `let {name} = ...`)"),
                        });
                    }
                }
                Stmt::SetSelfProp { prop, value, line } => {
                    let val = self.eval_expr(value, locals, entity, host, report, steps)?;
                    let num = val.as_number(*line)? as f32;
                    match prop.as_str() {
                        "x" => entity.position.x = num,
                        "y" => entity.position.y = num,
                        "z" => entity.position.z = num,
                        "rot_x" => entity.rotation_euler.x = num,
                        "rot_y" => entity.rotation_euler.y = num,
                        "rot_z" => entity.rotation_euler.z = num,
                        "scale_x" => entity.scale.x = num,
                        "scale_y" => entity.scale.y = num,
                        "scale_z" => entity.scale.z = num,
                        other => {
                            return Err(ScriptError::Runtime {
                                line: *line,
                                message: format!("unknown writable property `self.{other}`"),
                            });
                        }
                    }
                    entity.transform_dirty = true;
                }
                Stmt::If {
                    condition,
                    then_branch,
                    else_branch,
                    ..
                } => {
                    let cond = self.eval_expr(condition, locals, entity, host, report, steps)?;
                    let branch = if cond.is_truthy() {
                        then_branch
                    } else {
                        else_branch
                    };
                    let flow = self.exec_block(branch, locals, entity, host, report, steps)?;
                    if matches!(flow, ControlFlow::Return(_)) {
                        return Ok(flow);
                    }
                }
                Stmt::While {
                    condition, body, ..
                } => {
                    while self
                        .eval_expr(condition, locals, entity, host, report, steps)?
                        .is_truthy()
                    {
                        *steps += 1;
                        if *steps > MAX_STEPS_PER_CALL {
                            return Err(ScriptError::StepLimitExceeded {
                                limit: MAX_STEPS_PER_CALL,
                            });
                        }
                        let flow = self.exec_block(body, locals, entity, host, report, steps)?;
                        if matches!(flow, ControlFlow::Return(_)) {
                            return Ok(flow);
                        }
                    }
                }
                Stmt::Return { value, .. } => {
                    let val = match value {
                        Some(expr) => self.eval_expr(expr, locals, entity, host, report, steps)?,
                        None => ScriptValue::Null,
                    };
                    return Ok(ControlFlow::Return(val));
                }
                Stmt::Expr { expr, .. } => {
                    let _ = self.eval_expr(expr, locals, entity, host, report, steps)?;
                }
            }
        }
        Ok(ControlFlow::Continue)
    }

    fn eval_expr(
        &mut self,
        expr: &Expr,
        locals: &HashMap<String, ScriptValue>,
        entity: &mut EntityScriptState,
        host: ScriptHostView<'_>,
        report: &mut ScriptExecutionReport,
        steps: &mut usize,
    ) -> ScriptResult<ScriptValue> {
        match expr {
            Expr::Literal { value, .. } => Ok(value.clone()),
            Expr::Ident { name, line } => locals
                .get(name)
                .or_else(|| self.globals.get(name))
                .cloned()
                .ok_or_else(|| ScriptError::Runtime {
                    line: *line,
                    message: format!("undefined variable '{name}'"),
                }),
            Expr::GetSelfProp { prop, line } => match prop.as_str() {
                "x" => Ok(ScriptValue::Number(f64::from(entity.position.x))),
                "y" => Ok(ScriptValue::Number(f64::from(entity.position.y))),
                "z" => Ok(ScriptValue::Number(f64::from(entity.position.z))),
                "rot_x" => Ok(ScriptValue::Number(f64::from(entity.rotation_euler.x))),
                "rot_y" => Ok(ScriptValue::Number(f64::from(entity.rotation_euler.y))),
                "rot_z" => Ok(ScriptValue::Number(f64::from(entity.rotation_euler.z))),
                "scale_x" => Ok(ScriptValue::Number(f64::from(entity.scale.x))),
                "scale_y" => Ok(ScriptValue::Number(f64::from(entity.scale.y))),
                "scale_z" => Ok(ScriptValue::Number(f64::from(entity.scale.z))),
                "name" => Ok(ScriptValue::Str(entity.name.clone())),
                other => Err(ScriptError::Runtime {
                    line: *line,
                    message: format!("unknown property `self.{other}`"),
                }),
            },
            Expr::Unary { op, expr, line } => {
                let val = self.eval_expr(expr, locals, entity, host, report, steps)?;
                match op {
                    UnaryOp::Neg => Ok(ScriptValue::Number(-val.as_number(*line)?)),
                    UnaryOp::Not => Ok(ScriptValue::Bool(!val.is_truthy())),
                }
            }
            Expr::Binary {
                op,
                left,
                right,
                line,
            } => {
                if *op == BinaryOp::And {
                    let l = self.eval_expr(left, locals, entity, host, report, steps)?;
                    if !l.is_truthy() {
                        return Ok(ScriptValue::Bool(false));
                    }
                    let r = self.eval_expr(right, locals, entity, host, report, steps)?;
                    return Ok(ScriptValue::Bool(r.is_truthy()));
                }
                if *op == BinaryOp::Or {
                    let l = self.eval_expr(left, locals, entity, host, report, steps)?;
                    if l.is_truthy() {
                        return Ok(ScriptValue::Bool(true));
                    }
                    let r = self.eval_expr(right, locals, entity, host, report, steps)?;
                    return Ok(ScriptValue::Bool(r.is_truthy()));
                }

                let l = self.eval_expr(left, locals, entity, host, report, steps)?;
                let r = self.eval_expr(right, locals, entity, host, report, steps)?;
                match op {
                    BinaryOp::Add => match (&l, &r) {
                        (ScriptValue::Str(_), _) | (_, ScriptValue::Str(_)) => Ok(ScriptValue::Str(
                            format!("{}{}", l.to_display_string(), r.to_display_string()),
                        )),
                        _ => Ok(ScriptValue::Number(l.as_number(*line)? + r.as_number(*line)?)),
                    },
                    BinaryOp::Sub => Ok(ScriptValue::Number(l.as_number(*line)? - r.as_number(*line)?)),
                    BinaryOp::Mul => Ok(ScriptValue::Number(l.as_number(*line)? * r.as_number(*line)?)),
                    BinaryOp::Div => {
                        let denom = r.as_number(*line)?;
                        if denom.abs() < 1e-12 {
                            return Err(ScriptError::Runtime {
                                line: *line,
                                message: "division by zero".to_owned(),
                            });
                        }
                        Ok(ScriptValue::Number(l.as_number(*line)? / denom))
                    }
                    BinaryOp::Mod => {
                        let denom = r.as_number(*line)?;
                        if denom.abs() < 1e-12 {
                            return Err(ScriptError::Runtime {
                                line: *line,
                                message: "modulo by zero".to_owned(),
                            });
                        }
                        Ok(ScriptValue::Number(l.as_number(*line)? % denom))
                    }
                    BinaryOp::Eq => Ok(ScriptValue::Bool(l == r)),
                    BinaryOp::Neq => Ok(ScriptValue::Bool(l != r)),
                    BinaryOp::Lt => Ok(ScriptValue::Bool(l.as_number(*line)? < r.as_number(*line)?)),
                    BinaryOp::Lte => Ok(ScriptValue::Bool(l.as_number(*line)? <= r.as_number(*line)?)),
                    BinaryOp::Gt => Ok(ScriptValue::Bool(l.as_number(*line)? > r.as_number(*line)?)),
                    BinaryOp::Gte => Ok(ScriptValue::Bool(l.as_number(*line)? >= r.as_number(*line)?)),
                    BinaryOp::And | BinaryOp::Or => unreachable!(),
                }
            }
            Expr::Call { callee, args, line } => {
                let mut eval_args = Vec::with_capacity(args.len());
                for arg in args {
                    eval_args.push(self.eval_expr(arg, locals, entity, host, report, steps)?);
                }
                self.eval_call(callee, &eval_args, entity, host, report, steps, *line)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_call(
        &mut self,
        callee: &str,
        args: &[ScriptValue],
        entity: &mut EntityScriptState,
        host: ScriptHostView<'_>,
        report: &mut ScriptExecutionReport,
        steps: &mut usize,
        line: usize,
    ) -> ScriptResult<ScriptValue> {
        match callee {
            "log" => {
                let msg = args
                    .iter()
                    .map(ScriptValue::to_display_string)
                    .collect::<Vec<_>>()
                    .join(" ");
                report.commands.push(ScriptCommand::Log(msg));
                Ok(ScriptValue::Null)
            }
            "warn" => {
                let msg = args
                    .iter()
                    .map(ScriptValue::to_display_string)
                    .collect::<Vec<_>>()
                    .join(" ");
                report.commands.push(ScriptCommand::Warn(msg));
                Ok(ScriptValue::Null)
            }
            "time" => Ok(ScriptValue::Number(f64::from(host.elapsed_seconds))),
            "is_key_down" => {
                let key = parse_key_arg(args.first(), line)?;
                Ok(ScriptValue::Bool(host.input.is_key_down(key)))
            }
            "is_key_just_pressed" => {
                let key = parse_key_arg(args.first(), line)?;
                Ok(ScriptValue::Bool(host.input.is_key_just_pressed(key)))
            }
            "input_axis" => {
                let neg = parse_key_arg(args.first(), line)?;
                let pos = parse_key_arg(args.get(1), line)?;
                Ok(ScriptValue::Number(f64::from(host.input.key_axis(neg, pos))))
            }
            "move_by" => {
                let dx = arg_num(args, 0, line)? as f32;
                let dy = arg_num(args, 1, line)? as f32;
                let dz = args
                    .get(2)
                    .map(|v| v.as_number(line))
                    .transpose()?
                    .unwrap_or(0.0) as f32;
                entity.position += Vec3::new(dx, dy, dz);
                entity.transform_dirty = true;
                Ok(ScriptValue::Null)
            }
            "set_position" => {
                let x = arg_num(args, 0, line)? as f32;
                let y = arg_num(args, 1, line)? as f32;
                let z = args
                    .get(2)
                    .map(|v| v.as_number(line))
                    .transpose()?
                    .unwrap_or(entity.position.z as f64) as f32;
                entity.position = Vec3::new(x, y, z);
                entity.transform_dirty = true;
                Ok(ScriptValue::Null)
            }
            "rotate_y" => {
                let rad = arg_num(args, 0, line)? as f32;
                entity.rotation_euler.y += rad;
                entity.transform_dirty = true;
                Ok(ScriptValue::Null)
            }
            "set_scale" => {
                let x = arg_num(args, 0, line)? as f32;
                let y = args
                    .get(1)
                    .map(|v| v.as_number(line))
                    .transpose()?
                    .unwrap_or(f64::from(x)) as f32;
                let z = args
                    .get(2)
                    .map(|v| v.as_number(line))
                    .transpose()?
                    .unwrap_or(f64::from(y)) as f32;
                entity.scale = Vec3::new(x, y, z);
                entity.transform_dirty = true;
                Ok(ScriptValue::Null)
            }
            "play_sound" => {
                let path = match args.first() {
                    Some(ScriptValue::Str(s)) => s.clone(),
                    _ => {
                        return Err(ScriptError::Runtime {
                            line,
                            message: "play_sound(path, [volume]) expects a string path".to_owned(),
                        });
                    }
                };
                let volume = args
                    .get(1)
                    .map(|v| v.as_number(line))
                    .transpose()?
                    .unwrap_or(0.8) as f32;
                report.commands.push(ScriptCommand::PlaySound {
                    path,
                    volume: volume.clamp(0.0, 1.0),
                });
                Ok(ScriptValue::Null)
            }
            "jump_2d" => {
                let horiz = args
                    .first()
                    .map(|v| v.as_number(line))
                    .transpose()?
                    .unwrap_or(0.0) as f32;
                report.commands.push(ScriptCommand::Jump2D(horiz));
                Ok(ScriptValue::Null)
            }
            "bounce_3d" => {
                report.commands.push(ScriptCommand::Bounce3D);
                Ok(ScriptValue::Null)
            }
            "sin" => Ok(ScriptValue::Number(arg_num(args, 0, line)?.sin())),
            "cos" => Ok(ScriptValue::Number(arg_num(args, 0, line)?.cos())),
            "abs" => Ok(ScriptValue::Number(arg_num(args, 0, line)?.abs())),
            "sqrt" => Ok(ScriptValue::Number(arg_num(args, 0, line)?.max(0.0).sqrt())),
            "min" => Ok(ScriptValue::Number(
                arg_num(args, 0, line)?.min(arg_num(args, 1, line)?),
            )),
            "max" => Ok(ScriptValue::Number(
                arg_num(args, 0, line)?.max(arg_num(args, 1, line)?),
            )),
            "clamp" => {
                let v = arg_num(args, 0, line)?;
                let lo = arg_num(args, 1, line)?;
                let hi = arg_num(args, 2, line)?;
                Ok(ScriptValue::Number(v.clamp(lo, hi)))
            }
            "lerp" => {
                let a = arg_num(args, 0, line)?;
                let b = arg_num(args, 1, line)?;
                let t = arg_num(args, 2, line)?;
                Ok(ScriptValue::Number(a + (b - a) * t))
            }
            _ => self.eval_user_fn(callee, args, entity, host, report, steps, line),
        }
    }
}

enum ControlFlow {
    Continue,
    Return(ScriptValue),
}

fn arg_num(args: &[ScriptValue], idx: usize, line: usize) -> ScriptResult<f64> {
    args.get(idx)
        .ok_or_else(|| ScriptError::Runtime {
            line,
            message: format!("missing numeric argument #{}", idx + 1),
        })?
        .as_number(line)
}

fn parse_key_arg(val: Option<&ScriptValue>, line: usize) -> ScriptResult<KeyCode> {
    let name = match val {
        Some(ScriptValue::Str(s)) => s.as_str(),
        _ => {
            return Err(ScriptError::Runtime {
                line,
                message: "expected key name string (e.g. \"W\", \"Space\", \"ArrowUp\")".to_owned(),
            });
        }
    };
    parse_key_name(name).ok_or_else(|| ScriptError::Runtime {
        line,
        message: format!("unknown key name '{name}'"),
    })
}

/// Maps human-friendly key names used in ForgeScript to [`KeyCode`].
#[must_use]
pub fn parse_key_name(name: &str) -> Option<KeyCode> {
    match name.trim().to_ascii_lowercase().as_str() {
        "a" => Some(KeyCode::A),
        "b" => Some(KeyCode::B),
        "c" => Some(KeyCode::C),
        "d" => Some(KeyCode::D),
        "e" => Some(KeyCode::E),
        "f" => Some(KeyCode::F),
        "g" => Some(KeyCode::G),
        "h" => Some(KeyCode::H),
        "i" => Some(KeyCode::I),
        "j" => Some(KeyCode::J),
        "k" => Some(KeyCode::K),
        "l" => Some(KeyCode::L),
        "m" => Some(KeyCode::M),
        "n" => Some(KeyCode::N),
        "o" => Some(KeyCode::O),
        "p" => Some(KeyCode::P),
        "q" => Some(KeyCode::Q),
        "r" => Some(KeyCode::R),
        "s" => Some(KeyCode::S),
        "t" => Some(KeyCode::T),
        "u" => Some(KeyCode::U),
        "v" => Some(KeyCode::V),
        "w" => Some(KeyCode::W),
        "x" => Some(KeyCode::X),
        "y" => Some(KeyCode::Y),
        "z" => Some(KeyCode::Z),
        "space" => Some(KeyCode::Space),
        "enter" | "return" => Some(KeyCode::Enter),
        "escape" | "esc" => Some(KeyCode::Escape),
        "shift" | "lshift" | "shiftleft" => Some(KeyCode::ShiftLeft),
        "ctrl" | "lctrl" | "controlleft" => Some(KeyCode::ControlLeft),
        "up" | "arrowup" => Some(KeyCode::ArrowUp),
        "down" | "arrowdown" => Some(KeyCode::ArrowDown),
        "left" | "arrowleft" => Some(KeyCode::ArrowLeft),
        "right" | "arrowright" => Some(KeyCode::ArrowRight),
        "0" | "digit0" => Some(KeyCode::Digit0),
        "1" | "digit1" => Some(KeyCode::Digit1),
        "2" | "digit2" => Some(KeyCode::Digit2),
        "3" | "digit3" => Some(KeyCode::Digit3),
        "4" | "digit4" => Some(KeyCode::Digit4),
        "5" | "digit5" => Some(KeyCode::Digit5),
        "6" | "digit6" => Some(KeyCode::Digit6),
        "7" | "digit7" => Some(KeyCode::Digit7),
        "8" | "digit8" => Some(KeyCode::Digit8),
        "9" | "digit9" => Some(KeyCode::Digit9),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_exports_input_transform_and_sound_commands() {
        let src = r#"
            // Unity/Godot-style player controller
            export var speed = 100.0
            export var spin = 2.0

            fn on_start() {
                log("Started " + self.name)
            }

            fn on_update(dt) {
                let mx = input_axis("A", "D")
                self.x = self.x + mx * speed * dt
                rotate_y(spin * dt)
                if is_key_just_pressed("Space") {
                    play_sound("assets/audio/jump.wav", 0.7)
                }
            }
        "#;

        let mut overrides = HashMap::new();
        overrides.insert("speed".to_owned(), 200.0);

        let mut inst = ScriptInstance::from_source(src, &overrides).expect("valid script");
        assert_eq!(inst.program().exports.len(), 2);

        let mut state = EntityScriptState::from_transform("Hero", Transform::IDENTITY);
        let mut input = InputState::new();
        input.on_key_pressed(KeyCode::D);
        input.on_key_pressed(KeyCode::Space);
        let host = ScriptHostView {
            input: &input,
            elapsed_seconds: 0.5,
        };

        let start_rep = inst.call_on_start(&mut state, host).expect("on_start ok");
        assert_eq!(
            start_rep.commands,
            vec![ScriptCommand::Log("Started Hero".to_owned())]
        );

        let upd_rep = inst.call_on_update(0.5, &mut state, host).expect("on_update ok");
        assert!(state.transform_dirty);
        assert!((state.position.x - 100.0).abs() < 1e-4);
        assert!((state.rotation_euler.y - 1.0).abs() < 1e-4);
        assert!(matches!(
            upd_rep.commands.first(),
            Some(ScriptCommand::PlaySound { path, .. }) if path == "assets/audio/jump.wav"
        ));
    }

    #[test]
    fn detects_infinite_loops_safely_and_reports_syntax_line_numbers() {
        let bad_syntax = "fn broken(\n  let x = 1\n";
        let err = parse_script(bad_syntax).unwrap_err();
        assert!(matches!(err, ScriptError::Parse { line: 2, .. }));

        let infinite = "fn on_update(dt) { while true { let a = 1 } }";
        let mut inst = ScriptInstance::from_source(infinite, &HashMap::new()).expect("parses");
        let mut state = EntityScriptState::from_transform("Loop", Transform::IDENTITY);
        let input = InputState::new();
        let res = inst.call_on_update(
            0.016,
            &mut state,
            ScriptHostView {
                input: &input,
                elapsed_seconds: 0.0,
            },
        );
        assert!(matches!(res, Err(ScriptError::StepLimitExceeded { .. })));
    }
}
