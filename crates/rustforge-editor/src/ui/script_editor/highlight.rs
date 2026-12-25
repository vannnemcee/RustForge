//! Syntax highlighter (`LayoutJob`) and per-line minimap span generator for
//! ForgeScript (`.rf`), RON (`.ron`), and WGSL (`.wgsl`) files.
//!
//! Uses generous VS Code-style `CODE_LINE_HEIGHT` (`22.0` px) so line numbers and
//! code rows have comfortable vertical breathing room and 100% deterministic alignment.

use egui::text::LayoutJob;
use egui::{Color32, FontId, TextFormat};
use rustforge_script::BUILTIN_FUNCTIONS;

use crate::ui::theme;

/// Monospace font size in the code editor (sourced from unified `theme`).
pub const CODE_FONT_SIZE: f32 = theme::CODE_FONT_SIZE;

/// Fixed vertical line height in logical pixels (sourced from unified `theme`).
pub const CODE_LINE_HEIGHT: f32 = theme::CODE_LINE_HEIGHT;

/// Comment token highlight color.
pub const SYNTAX_COMMENT: Color32 = theme::SYNTAX_COMMENT;
/// Language keyword highlight color.
pub const SYNTAX_KEYWORD: Color32 = theme::SYNTAX_KEYWORD;
/// `self` and type identifier highlight color.
pub const SYNTAX_SELF: Color32 = theme::SYNTAX_SELF;
/// Built-in API and lifecycle function highlight color.
pub const SYNTAX_BUILTIN: Color32 = theme::SYNTAX_BUILTIN;
/// String literal highlight color.
pub const SYNTAX_STRING: Color32 = theme::SYNTAX_STRING;
/// Numeric and boolean literal highlight color.
pub const SYNTAX_NUMBER: Color32 = theme::SYNTAX_NUMBER;
/// Operator and punctuation highlight color.
pub const SYNTAX_PUNCT: Color32 = theme::SYNTAX_PUNCT;
/// Default identifier and plain text color.
pub const SYNTAX_IDENT: Color32 = theme::SYNTAX_IDENT;

/// Single colored horizontal run on one line, reused by both `LayoutJob` and the right-side Minimap.
#[derive(Debug, Clone, Copy)]
pub struct MinimapSpan {
    /// 0-based start character column.
    pub start_col: usize,
    /// 0-based exclusive end character column.
    pub end_col: usize,
    /// Syntax highlight color for this run.
    pub color: Color32,
}

/// Highlights `source` according to `extension` (`"rf"`, `"ron"`, `"wgsl"`, or plain text)
/// using [`CODE_FONT_SIZE`] and fixed [`CODE_LINE_HEIGHT`].
#[must_use]
pub fn highlight_code(source: &str, extension: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(CODE_FONT_SIZE);
    let is_wgsl = extension.eq_ignore_ascii_case("wgsl");
    let is_ron = extension.eq_ignore_ascii_case("ron");

    let push = |job: &mut LayoutJob, slice: &str, color: Color32, italics: bool| {
        if !slice.is_empty() {
            job.append(
                slice,
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color,
                    italics,
                    line_height: Some(CODE_LINE_HEIGHT),
                    ..Default::default()
                },
            );
        }
    };

    for (line_idx, line) in source.split('\n').enumerate() {
        if line_idx > 0 {
            push(&mut job, "\n", SYNTAX_IDENT, false);
        }
        tokenize_line_spans(line, is_wgsl, is_ron, |slice, color, italics| {
            push(&mut job, slice, color, italics);
        });
    }

    job
}

/// Produces compact colored horizontal spans for one line to render inside the VS Code Minimap.
#[must_use]
pub fn minimap_spans_for_line(line: &str, extension: &str) -> Vec<MinimapSpan> {
    let is_wgsl = extension.eq_ignore_ascii_case("wgsl");
    let is_ron = extension.eq_ignore_ascii_case("ron");
    let mut spans = Vec::new();
    let mut col = 0usize;

    tokenize_line_spans(line, is_wgsl, is_ron, |slice, color, _italics| {
        let char_len = slice.chars().count();
        let trimmed = slice.trim();
        if !trimmed.is_empty() {
            spans.push(MinimapSpan {
                start_col: col,
                end_col: col + char_len,
                color,
            });
        }
        col += char_len;
    });

    spans
}

fn tokenize_line_spans<'a>(
    line: &'a str,
    is_wgsl: bool,
    is_ron: bool,
    mut emit: impl FnMut(&'a str, Color32, bool),
) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        let b = bytes[i];
        // Single-line comments (`//`, or `#` for ForgeScript)
        if (!is_wgsl && !is_ron && b == b'#')
            || (b == b'/' && i + 1 < len && bytes[i + 1] == b'/')
        {
            emit(&line[i..], SYNTAX_COMMENT, true);
            break;
        }
        // String literal
        if b == b'"' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            emit(&line[start..i], SYNTAX_STRING, false);
            continue;
        }
        // Numeric literal
        if b.is_ascii_digit() {
            let start = i;
            while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            emit(&line[start..i], SYNTAX_NUMBER, false);
            continue;
        }
        // Identifiers / keywords / builtins
        if b.is_ascii_alphabetic() || b == b'_' || (is_wgsl && b == b'@') {
            let start = i;
            if b == b'@' {
                i += 1;
            }
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &line[start..i];
            let color = if is_wgsl {
                classify_wgsl_word(word)
            } else if is_ron {
                classify_ron_word(word)
            } else {
                classify_forgescript_word(word)
            };
            emit(word, color, false);
            continue;
        }
        // Whitespace or punctuation (UTF-8 safe)
        let ch = line[i..].chars().next().unwrap_or(' ');
        let next_i = i + ch.len_utf8();
        let col = if ch.is_whitespace() {
            SYNTAX_IDENT
        } else {
            SYNTAX_PUNCT
        };
        emit(&line[i..next_i], col, false);
        i = next_i;
    }
}

fn classify_forgescript_word(word: &str) -> Color32 {
    match word {
        "fn" | "func" | "let" | "var" | "export" | "if" | "else" | "while" | "return"
        | "and" | "or" | "not" => SYNTAX_KEYWORD,
        "true" | "false" | "null" => SYNTAX_NUMBER,
        "self" => SYNTAX_SELF,
        "on_start" | "on_update" => SYNTAX_BUILTIN,
        other if BUILTIN_FUNCTIONS.iter().any(|b| b.name == other) => SYNTAX_BUILTIN,
        _ => SYNTAX_IDENT,
    }
}

fn classify_wgsl_word(word: &str) -> Color32 {
    if word.starts_with('@') {
        return SYNTAX_BUILTIN;
    }
    match word {
        "fn" | "struct" | "let" | "var" | "const" | "return" | "if" | "else" | "for" | "while"
        | "uniform" => SYNTAX_KEYWORD,
        "f32" | "u32" | "i32" | "bool" | "vec2" | "vec3" | "vec4" | "mat4x4" | "texture_2d"
        | "sampler" => SYNTAX_SELF,
        "normalize" | "dot" | "max" | "min" | "clamp" | "mix" | "pow" | "length" | "reflect"
        | "textureSample" => SYNTAX_BUILTIN,
        _ => SYNTAX_IDENT,
    }
}

fn classify_ron_word(word: &str) -> Color32 {
    match word {
        "true" | "false" | "Some" | "None" => SYNTAX_KEYWORD,
        w if w.chars().next().is_some_and(char::is_uppercase) => SYNTAX_SELF,
        _ => SYNTAX_IDENT,
    }
}
