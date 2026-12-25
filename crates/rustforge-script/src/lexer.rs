//! Line-tracked lexer for ForgeScript (`.rf`).

use crate::ast::{ScriptError, ScriptResult};

/// Lexical token kinds produced by [`tokenize`].
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Keywords
    /// `fn`
    Fn,
    /// `let`
    Let,
    /// `var`
    Var,
    /// `export`
    Export,
    /// `if`
    If,
    /// `else`
    Else,
    /// `while`
    While,
    /// `return`
    Return,
    /// `true`
    True,
    /// `false`
    False,
    /// `null`
    Null,
    /// `self`
    SelfKw,

    // Literals & Identifiers
    /// Identifier (`speed`, `on_update`, `move_x`).
    Ident(String),
    /// Floating-point numeric literal.
    Number(f64),
    /// String literal (`"hello"`).
    Str(String),

    // Punctuation
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `{`
    LBrace,
    /// `}`
    RBrace,
    /// `,`
    Comma,
    /// `.`
    Dot,
    /// `;`
    Semicolon,

    // Operators
    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `*`
    Star,
    /// `/`
    Slash,
    /// `%`
    Percent,
    /// `=`
    Eq,
    /// `==`
    EqEq,
    /// `!=`
    BangEq,
    /// `!`
    Bang,
    /// `<`
    Lt,
    /// `<=`
    Lte,
    /// `>`
    Gt,
    /// `>=`
    Gte,
    /// `&&` or `and`
    AndAnd,
    /// `||` or `or`
    OrOr,
    /// End of input stream.
    Eof,
}

/// Token paired with its 1-based line number, 1-based column, and character length.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// Lexical kind.
    pub kind: TokenKind,
    /// 1-based source line number.
    pub line: usize,
    /// 1-based source column number (character offset within line).
    pub col: usize,
    /// Token length in characters (minimum 1).
    pub len: usize,
}

/// Lexer error paired with exact 1-based line, 1-based column, and character length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexDiagnostic {
    /// 1-based source line number.
    pub line: usize,
    /// 1-based source column number.
    pub col: usize,
    /// Span length in characters.
    pub len: usize,
    /// Human-readable error detail.
    pub message: String,
}

/// Converts ForgeScript source text into a vector of [`Token`]s ending with [`TokenKind::Eof`].
///
/// # Errors
///
/// Returns [`ScriptError::Lex`] on unterminated strings or invalid characters.
pub fn tokenize(source: &str) -> ScriptResult<Vec<Token>> {
    let (tokens, diagnostics) = tokenize_tolerant(source);
    if let Some(first) = diagnostics.into_iter().next() {
        return Err(ScriptError::Lex {
            line: first.line,
            message: first.message,
        });
    }
    Ok(tokens)
}

/// Fault-tolerant tokenizer returning all valid tokens plus any exact-span [`LexDiagnostic`]s.
///
/// Used by the editor's real-time analyzer and autocomplete so partial syntax errors on one line
/// still provide exact error spans and token information for surrounding lines.
#[must_use]
pub fn tokenize_tolerant(source: &str) -> (Vec<Token>, Vec<LexDiagnostic>) {
    let chars: Vec<char> = source.chars().collect();
    let len = chars.len();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();

    while i < len {
        let ch = chars[i];
        match ch {
            ' ' | '\t' | '\r' => {
                i += 1;
                col += 1;
            }
            '\n' => {
                line += 1;
                col = 1;
                i += 1;
            }
            '#' => {
                while i < len && chars[i] != '\n' {
                    i += 1;
                    col += 1;
                }
            }
            '/' if i + 1 < len && chars[i + 1] == '/' => {
                while i < len && chars[i] != '\n' {
                    i += 1;
                    col += 1;
                }
            }
            '(' => {
                tokens.push(Token { kind: TokenKind::LParen, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            ')' => {
                tokens.push(Token { kind: TokenKind::RParen, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            '{' => {
                tokens.push(Token { kind: TokenKind::LBrace, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            '}' => {
                tokens.push(Token { kind: TokenKind::RBrace, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            ',' => {
                tokens.push(Token { kind: TokenKind::Comma, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            '.' => {
                tokens.push(Token { kind: TokenKind::Dot, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            ';' => {
                tokens.push(Token { kind: TokenKind::Semicolon, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            '+' => {
                tokens.push(Token { kind: TokenKind::Plus, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            '-' => {
                tokens.push(Token { kind: TokenKind::Minus, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            '*' => {
                tokens.push(Token { kind: TokenKind::Star, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            '/' => {
                tokens.push(Token { kind: TokenKind::Slash, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            '%' => {
                tokens.push(Token { kind: TokenKind::Percent, line, col, len: 1 });
                i += 1;
                col += 1;
            }
            '=' => {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(Token { kind: TokenKind::EqEq, line, col, len: 2 });
                    i += 2;
                    col += 2;
                } else {
                    tokens.push(Token { kind: TokenKind::Eq, line, col, len: 1 });
                    i += 1;
                    col += 1;
                }
            }
            '!' => {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(Token { kind: TokenKind::BangEq, line, col, len: 2 });
                    i += 2;
                    col += 2;
                } else {
                    tokens.push(Token { kind: TokenKind::Bang, line, col, len: 1 });
                    i += 1;
                    col += 1;
                }
            }
            '<' => {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(Token { kind: TokenKind::Lte, line, col, len: 2 });
                    i += 2;
                    col += 2;
                } else {
                    tokens.push(Token { kind: TokenKind::Lt, line, col, len: 1 });
                    i += 1;
                    col += 1;
                }
            }
            '>' => {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(Token { kind: TokenKind::Gte, line, col, len: 2 });
                    i += 2;
                    col += 2;
                } else {
                    tokens.push(Token { kind: TokenKind::Gt, line, col, len: 1 });
                    i += 1;
                    col += 1;
                }
            }
            '&' if i + 1 < len && chars[i + 1] == '&' => {
                tokens.push(Token { kind: TokenKind::AndAnd, line, col, len: 2 });
                i += 2;
                col += 2;
            }
            '|' if i + 1 < len && chars[i + 1] == '|' => {
                tokens.push(Token { kind: TokenKind::OrOr, line, col, len: 2 });
                i += 2;
                col += 2;
            }
            '"' => {
                let start_line = line;
                let start_col = col;
                let start_i = i;
                i += 1;
                col += 1;
                let mut value = String::new();
                let mut closed = false;
                while i < len {
                    let c = chars[i];
                    if c == '"' {
                        closed = true;
                        i += 1;
                        col += 1;
                        break;
                    }
                    if c == '\n' {
                        break;
                    }
                    if c == '\\' && i + 1 < len {
                        i += 1;
                        col += 1;
                        match chars[i] {
                            'n' => value.push('\n'),
                            't' => value.push('\t'),
                            '"' => value.push('"'),
                            '\\' => value.push('\\'),
                            other => value.push(other),
                        }
                    } else {
                        value.push(c);
                    }
                    i += 1;
                    col += 1;
                }
                let span_len = (i - start_i).max(1);
                if !closed {
                    diagnostics.push(LexDiagnostic {
                        line: start_line,
                        col: start_col,
                        len: span_len,
                        message: "unterminated string literal".to_owned(),
                    });
                } else {
                    tokens.push(Token {
                        kind: TokenKind::Str(value),
                        line: start_line,
                        col: start_col,
                        len: span_len,
                    });
                }
            }
            c if c.is_ascii_digit() => {
                let start = i;
                let start_col = col;
                let mut has_dot = false;
                while i < len {
                    let cur = chars[i];
                    if cur.is_ascii_digit() {
                        i += 1;
                        col += 1;
                    } else if cur == '.' && !has_dot && i + 1 < len && chars[i + 1].is_ascii_digit()
                    {
                        has_dot = true;
                        i += 1;
                        col += 1;
                    } else {
                        break;
                    }
                }
                let raw: String = chars[start..i].iter().collect();
                let span_len = (i - start).max(1);
                match raw.parse::<f64>() {
                    Ok(num) => tokens.push(Token {
                        kind: TokenKind::Number(num),
                        line,
                        col: start_col,
                        len: span_len,
                    }),
                    Err(_) => diagnostics.push(LexDiagnostic {
                        line,
                        col: start_col,
                        len: span_len,
                        message: format!("invalid number literal '{raw}'"),
                    }),
                }
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                let start_col = col;
                while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                    col += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let span_len = (i - start).max(1);
                let kind = match word.as_str() {
                    "fn" | "func" => TokenKind::Fn,
                    "let" => TokenKind::Let,
                    "var" => TokenKind::Var,
                    "export" => TokenKind::Export,
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
                    "while" => TokenKind::While,
                    "return" => TokenKind::Return,
                    "true" => TokenKind::True,
                    "false" => TokenKind::False,
                    "null" => TokenKind::Null,
                    "self" => TokenKind::SelfKw,
                    "and" => TokenKind::AndAnd,
                    "or" => TokenKind::OrOr,
                    "not" => TokenKind::Bang,
                    _ => TokenKind::Ident(word),
                };
                tokens.push(Token {
                    kind,
                    line,
                    col: start_col,
                    len: span_len,
                });
            }
            other => {
                diagnostics.push(LexDiagnostic {
                    line,
                    col,
                    len: 1,
                    message: format!("unexpected character '{other}'"),
                });
                i += 1;
                col += 1;
            }
        }
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        line,
        col,
        len: 1,
    });
    (tokens, diagnostics)
}
