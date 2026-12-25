//! Abstract syntax tree, value representation, and error types for ForgeScript (`.rf`).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Result alias for ForgeScript parsing and execution.
pub type ScriptResult<T> = Result<T, ScriptError>;

/// Line-numbered syntax or runtime error emitted by ForgeScript.
#[derive(Debug, Clone, Error, PartialEq)]
pub enum ScriptError {
    /// Lexical error at a specific 1-based line number.
    #[error("Line {line}: syntax error — {message}")]
    Lex {
        /// 1-based line number.
        line: usize,
        /// Error detail.
        message: String,
    },

    /// Parser error at a specific 1-based line number.
    #[error("Line {line}: parse error — {message}")]
    Parse {
        /// 1-based line number.
        line: usize,
        /// Error detail.
        message: String,
    },

    /// Runtime evaluation error.
    #[error("Line {line}: runtime error — {message}")]
    Runtime {
        /// 1-based line number.
        line: usize,
        /// Error detail.
        message: String,
    },

    /// Guard against infinite loops inside user scripts.
    #[error("Script exceeded maximum execution step limit ({limit} steps) — check for infinite loops")]
    StepLimitExceeded {
        /// Configured step limit.
        limit: usize,
    },
}

/// Dynamic runtime value supported by ForgeScript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ScriptValue {
    /// Empty / void return value.
    Null,
    /// Double-precision floating-point number.
    Number(f64),
    /// Boolean flag.
    Bool(bool),
    /// UTF-8 string.
    Str(String),
}

impl ScriptValue {
    /// Converts value into a truthy boolean (`false`, `0.0`, `""`, `Null` are falsy).
    #[must_use]
    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(b) => *b,
            Self::Number(n) => *n != 0.0 && !n.is_nan(),
            Self::Str(s) => !s.is_empty(),
        }
    }

    /// Extracts an `f64` number or returns a runtime type error.
    ///
    /// # Errors
    ///
    /// Returns [`ScriptError::Runtime`] if the value is not numeric.
    pub fn as_number(&self, line: usize) -> ScriptResult<f64> {
        match self {
            Self::Number(n) => Ok(*n),
            other => Err(ScriptError::Runtime {
                line,
                message: format!("expected number, got {}", other.type_name()),
            }),
        }
    }

    /// Formats the value for `log(...)` and string concatenation.
    #[must_use]
    pub fn to_display_string(&self) -> String {
        match self {
            Self::Null => "null".to_owned(),
            Self::Bool(b) => b.to_string(),
            Self::Number(n) => {
                if (n.fract()).abs() < 1e-9 {
                    format!("{}", *n as i64)
                } else {
                    format!("{n:.3}")
                }
            }
            Self::Str(s) => s.clone(),
        }
    }

    /// Short type label for error messages.
    #[must_use]
    pub const fn type_name(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Number(_) => "number",
            Self::Bool(_) => "bool",
            Self::Str(_) => "string",
        }
    }
}

/// Top-level `export var name = default_value` declaration exposed in the Editor Inspector.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportDecl {
    /// Variable identifier.
    pub name: String,
    /// Default literal value.
    pub default_value: ScriptValue,
    /// 1-based source line number.
    pub line: usize,
}

/// Function declaration (`fn on_update(dt) { ... }`).
#[derive(Debug, Clone, PartialEq)]
pub struct FnDecl {
    /// Function name.
    pub name: String,
    /// Ordered parameter names.
    pub params: Vec<String>,
    /// Function body statements.
    pub body: Vec<Stmt>,
    /// 1-based source line number.
    pub line: usize,
}

/// Parsed ForgeScript module containing exported inspector variables and functions.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScriptProgram {
    /// Inspector-visible exported variables (`export var ...`).
    pub exports: Vec<ExportDecl>,
    /// Declared functions (`fn on_start()`, `fn on_update(dt)`, helper functions).
    pub functions: Vec<FnDecl>,
}

impl ScriptProgram {
    /// Looks up a declared function by name.
    #[must_use]
    pub fn find_function(&self, name: &str) -> Option<&FnDecl> {
        self.functions.iter().find(|f| f.name == name)
    }
}

/// Executable ForgeScript statement.
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// Local variable binding (`let x = expr` or `var x = expr`).
    Let {
        /// Variable identifier.
        name: String,
        /// Initializer expression.
        value: Expr,
        /// 1-based line number.
        line: usize,
    },
    /// Variable reassignment (`x = expr`).
    Assign {
        /// Target variable identifier.
        name: String,
        /// New value expression.
        value: Expr,
        /// 1-based line number.
        line: usize,
    },
    /// Entity property assignment (`self.x = expr`).
    SetSelfProp {
        /// Property name (`x`, `y`, `z`, `rot_x`, `rot_y`, `rot_z`, `scale_x`, `scale_y`, `scale_z`).
        prop: String,
        /// Value expression.
        value: Expr,
        /// 1-based line number.
        line: usize,
    },
    /// Conditional branch (`if cond { ... } else { ... }`).
    If {
        /// Condition expression.
        condition: Expr,
        /// Statements executed when truthy.
        then_branch: Vec<Stmt>,
        /// Optional statements executed when falsy.
        else_branch: Vec<Stmt>,
        /// 1-based line number.
        line: usize,
    },
    /// Bounded `while cond { ... }` loop.
    While {
        /// Loop continuation condition.
        condition: Expr,
        /// Loop body statements.
        body: Vec<Stmt>,
        /// 1-based line number.
        line: usize,
    },
    /// Early return from a function.
    Return {
        /// Optional return expression.
        value: Option<Expr>,
        /// 1-based line number.
        line: usize,
    },
    /// Bare expression statement (e.g., `log("hi")`).
    Expr {
        /// Evaluated expression.
        expr: Expr,
        /// 1-based line number.
        line: usize,
    },
}

/// Binary operators supported in ForgeScript expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    /// `+` (addition or string concatenation)
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `%`
    Mod,
    /// `==`
    Eq,
    /// `!=`
    Neq,
    /// `<`
    Lt,
    /// `<=`
    Lte,
    /// `>`
    Gt,
    /// `>=`
    Gte,
    /// `&&` / `and`
    And,
    /// `||` / `or`
    Or,
}

/// Unary prefix operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// Numeric negation `-x`
    Neg,
    /// Logical negation `!x` / `not x`
    Not,
}

/// ForgeScript expression AST node.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Literal constant value.
    Literal {
        /// Constant value.
        value: ScriptValue,
        /// 1-based line number.
        line: usize,
    },
    /// Variable lookup.
    Ident {
        /// Variable name.
        name: String,
        /// 1-based line number.
        line: usize,
    },
    /// Entity property lookup (`self.x`, `self.name`, etc.).
    GetSelfProp {
        /// Property name.
        prop: String,
        /// 1-based line number.
        line: usize,
    },
    /// Unary operation.
    Unary {
        /// Operator.
        op: UnaryOp,
        /// Operand expression.
        expr: Box<Expr>,
        /// 1-based line number.
        line: usize,
    },
    /// Binary operation.
    Binary {
        /// Operator.
        op: BinaryOp,
        /// Left-hand operand.
        left: Box<Expr>,
        /// Right-hand operand.
        right: Box<Expr>,
        /// 1-based line number.
        line: usize,
    },
    /// Function call (`move_by(1.0, 0.0, 0.0)`).
    Call {
        /// Function name.
        callee: String,
        /// Argument expressions.
        args: Vec<Expr>,
        /// 1-based line number.
        line: usize,
    },
}

impl Expr {
    /// Returns the 1-based line number associated with this expression.
    #[must_use]
    pub const fn line(&self) -> usize {
        match self {
            Self::Literal { line, .. }
            | Self::Ident { line, .. }
            | Self::GetSelfProp { line, .. }
            | Self::Unary { line, .. }
            | Self::Binary { line, .. }
            | Self::Call { line, .. } => *line,
        }
    }
}
