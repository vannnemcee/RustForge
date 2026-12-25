//! Real parser-backed diagnostics, symbol extraction, and context-aware autocomplete
//! for ForgeScript (`.rf`), powered directly by [`crate::lexer`] and [`crate::parser`].

use std::collections::HashSet;

use crate::ast::{ExportDecl, Expr, FnDecl, ScriptError, ScriptProgram, Stmt};
use crate::lexer::{Token, TokenKind, tokenize_tolerant};
use crate::parser::parse_tokens_with_span;

/// Severity of a ForgeScript editor diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    /// Syntax, lex, or static semantic error that prevents clean execution.
    Error,
    /// Non-fatal static warning (e.g. duplicate export declaration).
    Warning,
}

/// Exact-span diagnostic emitted by [`analyze_script`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptDiagnostic {
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number (character offset in line).
    pub col: usize,
    /// Length in characters to underline.
    pub length: usize,
    /// Error or warning severity.
    pub severity: DiagnosticSeverity,
    /// Human-readable message shown in Problems panel and hover tooltips.
    pub message: String,
}

/// Category of an autocomplete suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    /// Language keyword (`fn`, `export`, `let`, `if`, ...).
    Keyword,
    /// Built-in ForgeScript VM API function (`move_by`, `is_key_down`, ...).
    Builtin,
    /// User-declared function in this script (`fn helper()`).
    Function,
    /// Entity property on `self.*` (`self.x`, `self.rot_y`, ...).
    Property,
    /// Exported Inspector variable (`export var speed = 5.0`).
    ExportVar,
    /// Local variable (`let bob = ...`).
    LocalVar,
    /// Function parameter (`dt`).
    Parameter,
}

impl CompletionKind {
    /// Compact monochrome kind tag rendered in the autocomplete popup.
    #[must_use]
    pub const fn badge(self) -> &'static str {
        match self {
            Self::Keyword => "kw",
            Self::Builtin => "api",
            Self::Function => "fn",
            Self::Property => "prop",
            Self::ExportVar => "exp",
            Self::LocalVar => "var",
            Self::Parameter => "arg",
        }
    }
}

/// Single autocomplete candidate produced by [`complete_at`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    /// Display label in the completion popup.
    pub label: String,
    /// Text inserted when accepted.
    pub insert_text: String,
    /// Signature or description displayed beside the label.
    pub detail: String,
    /// Symbol category.
    pub kind: CompletionKind,
}

/// Authoritative descriptor of a built-in ForgeScript VM API symbol.
#[derive(Debug, Clone, Copy)]
pub struct ApiSymbol {
    /// Exact identifier recognized by `vm.rs`.
    pub name: &'static str,
    /// Insertion snippet when accepted in autocomplete.
    pub snippet: &'static str,
    /// Human-readable signature & behavior description.
    pub detail: &'static str,
}

/// Authoritative list of built-in functions implemented in [`crate::vm`].
pub const BUILTIN_FUNCTIONS: &[ApiSymbol] = &[
    ApiSymbol {
        name: "log",
        snippet: "log()",
        detail: "log(msg...) — Print info message to Console",
    },
    ApiSymbol {
        name: "warn",
        snippet: "warn()",
        detail: "warn(msg...) — Print warning to Console",
    },
    ApiSymbol {
        name: "time",
        snippet: "time()",
        detail: "time() -> number — Elapsed Play seconds",
    },
    ApiSymbol {
        name: "is_key_down",
        snippet: "is_key_down(\"\")",
        detail: "is_key_down(key) -> bool — True while key is held",
    },
    ApiSymbol {
        name: "is_key_just_pressed",
        snippet: "is_key_just_pressed(\"\")",
        detail: "is_key_just_pressed(key) -> bool — True on press frame",
    },
    ApiSymbol {
        name: "input_axis",
        snippet: "input_axis(\"A\", \"D\")",
        detail: "input_axis(neg, pos) -> -1..1 — Signed input axis",
    },
    ApiSymbol {
        name: "move_by",
        snippet: "move_by(0.0, 0.0, 0.0)",
        detail: "move_by(dx, dy, [dz]) — Translate entity position",
    },
    ApiSymbol {
        name: "set_position",
        snippet: "set_position(0.0, 0.0, 0.0)",
        detail: "set_position(x, y, [z]) — Set entity local position",
    },
    ApiSymbol {
        name: "rotate_y",
        snippet: "rotate_y()",
        detail: "rotate_y(radians) — Rotate entity around Y axis",
    },
    ApiSymbol {
        name: "set_scale",
        snippet: "set_scale(1.0, 1.0, 1.0)",
        detail: "set_scale(x, [y], [z]) — Set entity local scale",
    },
    ApiSymbol {
        name: "play_sound",
        snippet: "play_sound(\"assets/audio/jump.wav\", 0.8)",
        detail: "play_sound(path, [vol]) — Play audio clip via Kira",
    },
    ApiSymbol {
        name: "jump_2d",
        snippet: "jump_2d(0.0)",
        detail: "jump_2d([horiz_dir]) — Apply 2D physics jump impulse",
    },
    ApiSymbol {
        name: "bounce_3d",
        snippet: "bounce_3d()",
        detail: "bounce_3d() — Apply 3D physics bounce impulse",
    },
    ApiSymbol {
        name: "sin",
        snippet: "sin()",
        detail: "sin(rad) -> number — Sine",
    },
    ApiSymbol {
        name: "cos",
        snippet: "cos()",
        detail: "cos(rad) -> number — Cosine",
    },
    ApiSymbol {
        name: "abs",
        snippet: "abs()",
        detail: "abs(x) -> number — Absolute value",
    },
    ApiSymbol {
        name: "sqrt",
        snippet: "sqrt()",
        detail: "sqrt(x) -> number — Square root",
    },
    ApiSymbol {
        name: "min",
        snippet: "min(a, b)",
        detail: "min(a, b) -> number — Minimum of two numbers",
    },
    ApiSymbol {
        name: "max",
        snippet: "max(a, b)",
        detail: "max(a, b) -> number — Maximum of two numbers",
    },
    ApiSymbol {
        name: "clamp",
        snippet: "clamp(v, lo, hi)",
        detail: "clamp(v, lo, hi) -> number — Clamp number to range",
    },
    ApiSymbol {
        name: "lerp",
        snippet: "lerp(a, b, t)",
        detail: "lerp(a, b, t) -> number — Linear interpolation",
    },
];

/// Authoritative list of `self.*` properties implemented in [`crate::vm`].
pub const SELF_PROPERTIES: &[ApiSymbol] = &[
    ApiSymbol { name: "x", snippet: "x", detail: "number — Local X position (R/W)" },
    ApiSymbol { name: "y", snippet: "y", detail: "number — Local Y position (R/W)" },
    ApiSymbol { name: "z", snippet: "z", detail: "number — Local Z position (R/W)" },
    ApiSymbol { name: "rot_x", snippet: "rot_x", detail: "number — Euler X rotation in radians (R/W)" },
    ApiSymbol { name: "rot_y", snippet: "rot_y", detail: "number — Euler Y rotation in radians (R/W)" },
    ApiSymbol { name: "rot_z", snippet: "rot_z", detail: "number — Euler Z rotation in radians (R/W)" },
    ApiSymbol { name: "scale_x", snippet: "scale_x", detail: "number — Local X scale (R/W)" },
    ApiSymbol { name: "scale_y", snippet: "scale_y", detail: "number — Local Y scale (R/W)" },
    ApiSymbol { name: "scale_z", snippet: "scale_z", detail: "number — Local Z scale (R/W)" },
    ApiSymbol { name: "name", snippet: "name", detail: "string — Entity display name (read-only)" },
];

/// ForgeScript language keywords and lifecycle hooks.
pub const KEYWORDS: &[ApiSymbol] = &[
    ApiSymbol { name: "export", snippet: "export var ", detail: "Declare Inspector-editable variable" },
    ApiSymbol { name: "fn", snippet: "fn ", detail: "Declare a function (`fn on_update(dt) { ... }`)" },
    ApiSymbol { name: "let", snippet: "let ", detail: "Declare a local variable" },
    ApiSymbol { name: "var", snippet: "var ", detail: "Declare a variable" },
    ApiSymbol { name: "if", snippet: "if ", detail: "Conditional branch" },
    ApiSymbol { name: "else", snippet: "else ", detail: "Alternative branch" },
    ApiSymbol { name: "while", snippet: "while ", detail: "Bounded loop" },
    ApiSymbol { name: "return", snippet: "return ", detail: "Return from current function" },
    ApiSymbol { name: "self", snippet: "self.", detail: "Current entity transform & name" },
    ApiSymbol { name: "true", snippet: "true", detail: "Boolean true literal" },
    ApiSymbol { name: "false", snippet: "false", detail: "Boolean false literal" },
    ApiSymbol { name: "null", snippet: "null", detail: "Empty null literal" },
    ApiSymbol { name: "on_start", snippet: "fn on_start() {\n    \n}", detail: "Lifecycle hook — runs once on Play" },
    ApiSymbol { name: "on_update", snippet: "fn on_update(dt) {\n    \n}", detail: "Lifecycle hook — runs every frame" },
];

/// Result of running the real ForgeScript lexer, parser, and static checker on a buffer.
#[derive(Debug, Clone, Default)]
pub struct ScriptAnalysis {
    /// All lex, parse, and semantic diagnostics with exact 1-based `(line, col, length)`.
    pub diagnostics: Vec<ScriptDiagnostic>,
    /// Successfully parsed AST program (when lex & parse succeeded).
    pub program: Option<ScriptProgram>,
    /// Exported variable names discovered from AST (or token fallback while mid-typing).
    pub exports: Vec<ExportDecl>,
    /// Functions discovered from AST (or token fallback while mid-typing).
    pub functions: Vec<FnDecl>,
    /// Local variables `(name, line)` discovered in the script.
    pub local_vars: Vec<(String, usize)>,
}

impl ScriptAnalysis {
    /// Returns `true` if there are zero [`DiagnosticSeverity::Error`] diagnostics.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error)
    }

    /// Number of error diagnostics.
    #[must_use]
    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .count()
    }

    /// Number of warning diagnostics.
    #[must_use]
    pub fn warning_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Warning)
            .count()
    }

    /// Returns the name of the function declaration enclosing 1-based `line`, if any.
    #[must_use]
    pub fn enclosing_function(&self, line: usize) -> Option<&str> {
        self.functions
            .iter()
            .rev()
            .find(|f| f.line <= line)
            .map(|f| f.name.as_str())
    }
}

/// Runs the real ForgeScript lexer, recursive-descent parser, and static analyzer on `source`.
#[must_use]
pub fn analyze_script(source: &str) -> ScriptAnalysis {
    let (tokens, lex_diags) = tokenize_tolerant(source);
    let mut diagnostics: Vec<ScriptDiagnostic> = lex_diags
        .into_iter()
        .map(|d| ScriptDiagnostic {
            line: d.line,
            col: d.col,
            length: d.len.max(1),
            severity: DiagnosticSeverity::Error,
            message: d.message,
        })
        .collect();

    if diagnostics.is_empty() {
        match parse_tokens_with_span(tokens.clone()) {
            Ok(program) => {
                let mut local_vars = Vec::new();
                collect_program_semantics(&program, &tokens, &mut local_vars, &mut diagnostics);
                return ScriptAnalysis {
                    diagnostics,
                    exports: program.exports.clone(),
                    functions: program.functions.clone(),
                    program: Some(program),
                    local_vars,
                };
            }
            Err((err, col, len)) => {
                let (line, message) = match err {
                    ScriptError::Lex { line, message }
                    | ScriptError::Parse { line, message }
                    | ScriptError::Runtime { line, message } => (line, message),
                    ScriptError::StepLimitExceeded { limit } => {
                        (1, format!("step limit exceeded ({limit})"))
                    }
                };
                diagnostics.push(ScriptDiagnostic {
                    line,
                    col: col.max(1),
                    length: len.max(1),
                    severity: DiagnosticSeverity::Error,
                    message,
                });
            }
        }
    }

    // Partial/error-recovery symbol extraction from valid tokens so autocomplete works mid-typing
    let (exports, functions, local_vars) = extract_symbols_from_tokens(&tokens);
    ScriptAnalysis {
        diagnostics,
        program: None,
        exports,
        functions,
        local_vars,
    }
}

fn collect_program_semantics(
    program: &ScriptProgram,
    tokens: &[Token],
    local_vars: &mut Vec<(String, usize)>,
    diagnostics: &mut Vec<ScriptDiagnostic>,
) {
    let mut seen_exports = HashSet::new();
    for exp in &program.exports {
        if !seen_exports.insert(exp.name.as_str()) {
            let (col, len) = find_ident_span(tokens, exp.line, &exp.name);
            diagnostics.push(ScriptDiagnostic {
                line: exp.line,
                col,
                length: len,
                severity: DiagnosticSeverity::Warning,
                message: format!("duplicate `export var {}` declaration", exp.name),
            });
        }
    }

    let mut known_fns: HashSet<&str> = BUILTIN_FUNCTIONS.iter().map(|s| s.name).collect();
    for f in &program.functions {
        known_fns.insert(f.name.as_str());
    }
    let known_self_props: HashSet<&str> = SELF_PROPERTIES.iter().map(|s| s.name).collect();

    for func in &program.functions {
        check_stmts(
            &func.body,
            &known_fns,
            &known_self_props,
            tokens,
            local_vars,
            diagnostics,
        );
    }
}

fn check_stmts(
    stmts: &[Stmt],
    known_fns: &HashSet<&str>,
    known_self_props: &HashSet<&str>,
    tokens: &[Token],
    local_vars: &mut Vec<(String, usize)>,
    diagnostics: &mut Vec<ScriptDiagnostic>,
) {
    for stmt in stmts {
        match stmt {
            Stmt::Let { name, value, line } => {
                local_vars.push((name.clone(), *line));
                check_expr(value, known_fns, known_self_props, tokens, diagnostics);
            }
            Stmt::Assign { value, .. } => {
                check_expr(value, known_fns, known_self_props, tokens, diagnostics);
            }
            Stmt::SetSelfProp { prop, value, line } => {
                if prop == "name" {
                    let (col, len) = find_ident_span(tokens, *line, prop);
                    diagnostics.push(ScriptDiagnostic {
                        line: *line,
                        col,
                        length: len,
                        severity: DiagnosticSeverity::Error,
                        message: "`self.name` is read-only".to_owned(),
                    });
                } else if !known_self_props.contains(prop.as_str()) {
                    let (col, len) = find_ident_span(tokens, *line, prop);
                    diagnostics.push(ScriptDiagnostic {
                        line: *line,
                        col,
                        length: len,
                        severity: DiagnosticSeverity::Error,
                        message: format!("unknown property `self.{prop}`"),
                    });
                }
                check_expr(value, known_fns, known_self_props, tokens, diagnostics);
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                check_expr(condition, known_fns, known_self_props, tokens, diagnostics);
                check_stmts(
                    then_branch,
                    known_fns,
                    known_self_props,
                    tokens,
                    local_vars,
                    diagnostics,
                );
                check_stmts(
                    else_branch,
                    known_fns,
                    known_self_props,
                    tokens,
                    local_vars,
                    diagnostics,
                );
            }
            Stmt::While {
                condition, body, ..
            } => {
                check_expr(condition, known_fns, known_self_props, tokens, diagnostics);
                check_stmts(body, known_fns, known_self_props, tokens, local_vars, diagnostics);
            }
            Stmt::Return { value, .. } => {
                if let Some(expr) = value {
                    check_expr(expr, known_fns, known_self_props, tokens, diagnostics);
                }
            }
            Stmt::Expr { expr, .. } => {
                check_expr(expr, known_fns, known_self_props, tokens, diagnostics);
            }
        }
    }
}

fn check_expr(
    expr: &Expr,
    known_fns: &HashSet<&str>,
    known_self_props: &HashSet<&str>,
    tokens: &[Token],
    diagnostics: &mut Vec<ScriptDiagnostic>,
) {
    match expr {
        Expr::Literal { .. } | Expr::Ident { .. } => {}
        Expr::GetSelfProp { prop, line } => {
            if !known_self_props.contains(prop.as_str()) {
                let (col, len) = find_ident_span(tokens, *line, prop);
                diagnostics.push(ScriptDiagnostic {
                    line: *line,
                    col,
                    length: len,
                    severity: DiagnosticSeverity::Error,
                    message: format!("unknown property `self.{prop}`"),
                });
            }
        }
        Expr::Unary { expr, .. } => {
            check_expr(expr, known_fns, known_self_props, tokens, diagnostics);
        }
        Expr::Binary { left, right, .. } => {
            check_expr(left, known_fns, known_self_props, tokens, diagnostics);
            check_expr(right, known_fns, known_self_props, tokens, diagnostics);
        }
        Expr::Call { callee, args, line } => {
            if !known_fns.contains(callee.as_str()) {
                let (col, len) = find_ident_span(tokens, *line, callee);
                diagnostics.push(ScriptDiagnostic {
                    line: *line,
                    col,
                    length: len,
                    severity: DiagnosticSeverity::Error,
                    message: format!("undefined function `{callee}`"),
                });
            }
            for arg in args {
                check_expr(arg, known_fns, known_self_props, tokens, diagnostics);
            }
        }
    }
}

fn find_ident_span(tokens: &[Token], line: usize, ident: &str) -> (usize, usize) {
    tokens
        .iter()
        .find(|t| t.line == line && matches!(&t.kind, TokenKind::Ident(s) if s == ident))
        .map_or((1, ident.len().max(1)), |t| (t.col.max(1), t.len.max(1)))
}

fn extract_symbols_from_tokens(
    tokens: &[Token],
) -> (Vec<ExportDecl>, Vec<FnDecl>, Vec<(String, usize)>) {
    let mut exports = Vec::new();
    let mut functions = Vec::new();
    let mut locals = Vec::new();

    let mut i = 0usize;
    while i < tokens.len() {
        match &tokens[i].kind {
            TokenKind::Export => {
                if let Some(Token {
                    kind: TokenKind::Ident(name),
                    line,
                    ..
                }) = tokens.get(i + 2)
                {
                    exports.push(ExportDecl {
                        name: name.clone(),
                        default_value: crate::ast::ScriptValue::Null,
                        line: *line,
                    });
                }
            }
            TokenKind::Fn => {
                if let Some(Token {
                    kind: TokenKind::Ident(name),
                    line,
                    ..
                }) = tokens.get(i + 1)
                {
                    let mut params = Vec::new();
                    let mut j = i + 2;
                    if matches!(tokens.get(j).map(|t| &t.kind), Some(TokenKind::LParen)) {
                        j += 1;
                        while let Some(tok) = tokens.get(j) {
                            match &tok.kind {
                                TokenKind::Ident(p) => params.push(p.clone()),
                                TokenKind::Comma => {}
                                _ => break,
                            }
                            j += 1;
                        }
                    }
                    functions.push(FnDecl {
                        name: name.clone(),
                        params,
                        body: Vec::new(),
                        line: *line,
                    });
                }
            }
            TokenKind::Let | TokenKind::Var => {
                let prev_is_export = i > 0 && tokens[i - 1].kind == TokenKind::Export;
                if !prev_is_export {
                    if let Some(Token {
                        kind: TokenKind::Ident(name),
                        line,
                        ..
                    }) = tokens.get(i + 1)
                    {
                        locals.push((name.clone(), *line));
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }

    (exports, functions, locals)
}

/// Computes real parser-backed autocomplete suggestions at 1-based `(cursor_line, cursor_col)`.
///
/// Returns `(typed_prefix, sorted_items)`.
#[must_use]
pub fn complete_at(
    source: &str,
    analysis: &ScriptAnalysis,
    cursor_line: usize,
    cursor_col: usize,
) -> (String, Vec<CompletionItem>) {
    let line_text = source
        .split('\n')
        .nth(cursor_line.saturating_sub(1))
        .unwrap_or("");
    let chars: Vec<char> = line_text.chars().collect();
    let col_idx = cursor_col.saturating_sub(1).min(chars.len());

    // Do not suggest inside a line comment
    let before_cursor: String = chars[..col_idx].iter().collect();
    if before_cursor.contains("//") || before_cursor.contains('#') {
        return (String::new(), Vec::new());
    }

    // Walk backward across identifier characters to find the active prefix
    let mut start = col_idx;
    while start > 0 && (chars[start - 1].is_ascii_alphanumeric() || chars[start - 1] == '_') {
        start -= 1;
    }
    let prefix: String = chars[start..col_idx].iter().collect();
    let prefix_lower = prefix.to_ascii_lowercase();

    // Check if immediately preceded by `self.`
    let before_prefix: String = chars[..start].iter().collect();
    let is_self_member = before_prefix.ends_with("self.");

    let mut items = Vec::new();
    let mut seen = HashSet::new();

    if is_self_member {
        for prop in SELF_PROPERTIES {
            if prefix_lower.is_empty()
                || prop.name.to_ascii_lowercase().starts_with(&prefix_lower)
            {
                items.push(CompletionItem {
                    label: prop.name.to_owned(),
                    insert_text: prop.snippet.to_owned(),
                    detail: prop.detail.to_owned(),
                    kind: CompletionKind::Property,
                });
            }
        }
        return (prefix, items);
    }

    let matches_prefix = |name: &str| {
        prefix_lower.is_empty() || name.to_ascii_lowercase().starts_with(&prefix_lower)
    };

    // 1. Parameters of the enclosing function
    if let Some(func) = analysis
        .functions
        .iter()
        .rev()
        .find(|f| f.line <= cursor_line)
    {
        for p in &func.params {
            if matches_prefix(p) && seen.insert(p.clone()) {
                items.push(CompletionItem {
                    label: p.clone(),
                    insert_text: p.clone(),
                    detail: format!("parameter of fn {}", func.name),
                    kind: CompletionKind::Parameter,
                });
            }
        }
    }

    // 2. Local variables declared at or above cursor line
    for (var_name, decl_line) in &analysis.local_vars {
        if *decl_line <= cursor_line && matches_prefix(var_name) && seen.insert(var_name.clone()) {
            items.push(CompletionItem {
                label: var_name.clone(),
                insert_text: var_name.clone(),
                detail: format!("local var (line {decl_line})"),
                kind: CompletionKind::LocalVar,
            });
        }
    }

    // 3. Exported inspector variables
    for exp in &analysis.exports {
        if matches_prefix(&exp.name) && seen.insert(exp.name.clone()) {
            items.push(CompletionItem {
                label: exp.name.clone(),
                insert_text: exp.name.clone(),
                detail: format!("export var = {}", exp.default_value.to_display_string()),
                kind: CompletionKind::ExportVar,
            });
        }
    }

    // 4. User-declared functions in this script
    for func in &analysis.functions {
        if matches_prefix(&func.name) && seen.insert(func.name.clone()) {
            let sig = format!("fn {}({})", func.name, func.params.join(", "));
            let insert = if func.params.is_empty() {
                format!("{}()", func.name)
            } else {
                format!("{}({})", func.name, func.params.join(", "))
            };
            items.push(CompletionItem {
                label: func.name.clone(),
                insert_text: insert,
                detail: sig,
                kind: CompletionKind::Function,
            });
        }
    }

    // 5. Authoritative ForgeScript built-in API functions
    for sym in BUILTIN_FUNCTIONS {
        if matches_prefix(sym.name) && seen.insert(sym.name.to_owned()) {
            items.push(CompletionItem {
                label: sym.name.to_owned(),
                insert_text: sym.snippet.to_owned(),
                detail: sym.detail.to_owned(),
                kind: CompletionKind::Builtin,
            });
        }
    }

    // 6. ForgeScript keywords
    for kw in KEYWORDS {
        if matches_prefix(kw.name) && seen.insert(kw.name.to_owned()) {
            items.push(CompletionItem {
                label: kw.name.to_owned(),
                insert_text: kw.snippet.to_owned(),
                detail: kw.detail.to_owned(),
                kind: CompletionKind::Keyword,
            });
        }
    }

    (prefix, items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_exact_parser_and_semantic_diagnostics_with_columns() {
        let valid = r#"
export var speed = 5.0
fn on_update(dt) {
    let dx = input_axis("A", "D") * speed * dt
    move_by(dx, 0.0, 0.0)
    self.x = self.x + dx
}
"#;
        let ok = analyze_script(valid);
        assert!(!ok.has_errors(), "unexpected errors: {:?}", ok.diagnostics);
        assert_eq!(ok.exports.len(), 1);
        assert_eq!(ok.functions.len(), 1);
        assert_eq!(ok.enclosing_function(5), Some("on_update"));

        let broken = r#"
fn on_update(dt) {
    self.nonexistent = 1.0
    unknown_helper(42)
}
"#;
        let bad = analyze_script(broken);
        assert_eq!(bad.error_count(), 2);
        assert_eq!(bad.diagnostics[0].line, 3);
        assert!(bad.diagnostics[0].col > 1);
        assert!(bad.diagnostics[0].message.contains("nonexistent"));
        assert_eq!(bad.diagnostics[1].line, 4);
        assert!(bad.diagnostics[1].message.contains("unknown_helper"));
    }

    #[test]
    fn provides_real_context_aware_autocomplete_for_self_and_scope_symbols() {
        let src = "export var jump_power = 8.0\nfn on_update(dt) {\n    let local_vel = dt\n    self.r\n}\n";
        let analysis = analyze_script(src);

        // After `self.r` on line 4 col 11 -> only `rot_x`, `rot_y`, `rot_z`
        let (prefix, items) = complete_at(src, &analysis, 4, 11);
        assert_eq!(prefix, "r");
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, vec!["rot_x", "rot_y", "rot_z"]);

        // Inside `on_update` typing `ju` -> `jump_power` (export var) and `jump_2d` (builtin)
        let src2 = "export var jump_power = 8.0\nfn on_update(dt) {\n    ju\n}\n";
        let analysis2 = analyze_script(src2);
        let (p2, items2) = complete_at(src2, &analysis2, 3, 7);
        assert_eq!(p2, "ju");
        let labels2: Vec<&str> = items2.iter().map(|i| i.label.as_str()).collect();
        assert!(labels2.contains(&"jump_power"));
        assert!(labels2.contains(&"jump_2d"));
    }
}
