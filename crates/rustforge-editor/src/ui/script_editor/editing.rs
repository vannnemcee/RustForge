//! Pure, unit-tested text editing primitives for the native VS Code-style ForgeScript editor:
//! line/column conversion, Enter auto-indent, bracket/quote auto-close, `Ctrl+/` comment toggle,
//! Find/Replace matching, and parser-backed autocomplete insertion.

/// Converts a 0-based character offset in `text` into 1-based `(line, col)`.
#[must_use]
pub fn char_index_to_line_col(text: &str, char_idx: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    for (idx, ch) in text.chars().enumerate() {
        if idx >= char_idx {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Converts 1-based `(line, col)` into a clamped 0-based character offset in `text`.
#[must_use]
pub fn line_col_to_char_index(text: &str, target_line: usize, target_col: usize) -> usize {
    let target_line = target_line.max(1);
    let target_col = target_col.max(1);
    let mut cur_line = 1usize;
    let mut cur_col = 1usize;
    for (idx, ch) in text.chars().enumerate() {
        if cur_line == target_line && cur_col == target_col {
            return idx;
        }
        if ch == '\n' {
            if cur_line == target_line {
                return idx;
            }
            cur_line += 1;
            cur_col = 1;
        } else {
            cur_col += 1;
        }
    }
    text.chars().count()
}

/// Converts a 0-based character offset into a UTF-8 byte offset clamped to `text.len()`.
#[must_use]
pub fn byte_index_from_char(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map_or(text.len(), |(byte_i, _)| byte_i)
}

/// Inserts a newline at `caret_char` with VS Code-style auto-indent.
///
/// - Preserves leading spaces of the current line.
/// - Adds 4 spaces if the trimmed line before the caret ends with `{`.
/// - When pressing Enter between `{` and `}`, expands into an indented inner line
///   plus properly aligned closing `}` on the next line.
#[must_use]
pub fn apply_enter_auto_indent(text: &str, caret_char: usize) -> (String, usize) {
    let chars: Vec<char> = text.chars().collect();
    let caret = caret_char.min(chars.len());

    // Find start of the current line
    let mut line_start = caret;
    while line_start > 0 && chars[line_start - 1] != '\n' {
        line_start -= 1;
    }

    // Measure leading spaces/tabs on the current line
    let mut indent = String::new();
    for &c in &chars[line_start..caret] {
        if c == ' ' || c == '\t' {
            indent.push(c);
        } else {
            break;
        }
    }

    let before_trim: String = chars[line_start..caret]
        .iter()
        .collect::<String>()
        .trim_end()
        .to_owned();
    let opens_block = before_trim.ends_with('{');
    let next_is_close_brace = chars.get(caret).copied() == Some('}');

    let insertion = if opens_block && next_is_close_brace {
        format!("\n{indent}    \n{indent}")
    } else if opens_block {
        format!("\n{indent}    ")
    } else {
        format!("\n{indent}")
    };

    let caret_advance = if opens_block {
        1 + indent.chars().count() + 4
    } else {
        1 + indent.chars().count()
    };

    let byte_pos = byte_index_from_char(text, caret);
    let mut out = String::with_capacity(text.len() + insertion.len());
    out.push_str(&text[..byte_pos]);
    out.push_str(&insertion);
    out.push_str(&text[byte_pos..]);
    (out, caret + caret_advance)
}

/// Detects single-character auto-close bracket/quote typing between `prev` and `curr`
/// when the caret sits at `caret_char` (just after the typed character).
///
/// Handles:
/// - Typing `(`, `{`, `[`, or `"` auto-inserts its closing partner right after the caret.
/// - Typing `)`, `}`, `]`, or `"` when the exact same closing character already sits
///   immediately after the caret skips over it instead of duplicating it.
#[must_use]
pub fn maybe_apply_auto_close(
    prev: &str,
    curr: &str,
    caret_char: usize,
) -> Option<(String, usize)> {
    let prev_chars: Vec<char> = prev.chars().collect();
    let curr_chars: Vec<char> = curr.chars().collect();

    // Only react to a single-character insertion at `caret_char - 1`
    if curr_chars.len() != prev_chars.len() + 1 || caret_char == 0 || caret_char > curr_chars.len()
    {
        return None;
    }

    let inserted_idx = caret_char - 1;
    if prev_chars[..inserted_idx] != curr_chars[..inserted_idx]
        || prev_chars[inserted_idx..] != curr_chars[caret_char..]
    {
        return None;
    }

    let typed = curr_chars[inserted_idx];
    let next_char = curr_chars.get(caret_char).copied();

    // Skip over existing closing char if user typed the same closer
    if matches!(typed, ')' | '}' | ']' | '"') && next_char == Some(typed) {
        let mut out_chars = curr_chars;
        out_chars.remove(caret_char);
        let out: String = out_chars.into_iter().collect();
        return Some((out, caret_char));
    }

    // Auto-insert matching closer when next char is whitespace, EOL, or closing punctuation
    let allow_close = next_char.is_none_or(|c| {
        c.is_whitespace() || matches!(c, ')' | '}' | ']' | ',' | ';')
    });
    if !allow_close {
        return None;
    }

    let closer = match typed {
        '(' => ')',
        '{' => '}',
        '[' => ']',
        '"' => '"',
        _ => return None,
    };

    let mut out_chars = curr_chars;
    out_chars.insert(caret_char, closer);
    let out: String = out_chars.into_iter().collect();
    Some((out, caret_char))
}

/// Inserts 4 spaces at `caret_char` (replacing `Tab` focus-loss inside the code editor).
#[must_use]
pub fn insert_spaces_tab(text: &str, caret_char: usize) -> (String, usize) {
    let byte_pos = byte_index_from_char(text, caret_char);
    let mut out = String::with_capacity(text.len() + 4);
    out.push_str(&text[..byte_pos]);
    out.push_str("    ");
    out.push_str(&text[byte_pos..]);
    (out, caret_char + 4)
}

/// Toggles `// ` single-line comments across all lines covered by `[start_char..=end_char]` (`Ctrl+/`).
///
/// If every non-empty selected line already starts with `//`, uncomments them; otherwise comments them.
#[must_use]
pub fn toggle_line_comments(text: &str, start_char: usize, end_char: usize) -> (String, usize) {
    let (lo, hi) = if start_char <= end_char {
        (start_char, end_char)
    } else {
        (end_char, start_char)
    };
    let (start_line, _) = char_index_to_line_col(text, lo);
    let (end_line, _) = char_index_to_line_col(text, hi);

    let mut lines: Vec<String> = text.split('\n').map(ToOwned::to_owned).collect();
    let first_idx = start_line.saturating_sub(1).min(lines.len().saturating_sub(1));
    let last_idx = end_line.saturating_sub(1).min(lines.len().saturating_sub(1));

    let all_commented = (first_idx..=last_idx)
        .filter(|&idx| !lines[idx].trim().is_empty())
        .all(|idx| lines[idx].trim_start().starts_with("//"));

    let mut caret_delta: isize = 0;
    for (idx, line) in lines
        .iter_mut()
        .enumerate()
        .take(last_idx + 1)
        .skip(first_idx)
    {
        if all_commented {
            let ws_len = line.len() - line.trim_start().len();
            if line[ws_len..].starts_with("// ") {
                line.replace_range(ws_len..ws_len + 3, "");
                if idx == first_idx {
                    caret_delta -= 3;
                }
            } else if line[ws_len..].starts_with("//") {
                line.replace_range(ws_len..ws_len + 2, "");
                if idx == first_idx {
                    caret_delta -= 2;
                }
            }
        } else {
            let ws_len = line.len() - line.trim_start().len();
            line.insert_str(ws_len, "// ");
            if idx == first_idx {
                caret_delta += 3;
            }
        }
    }

    let out = lines.join("\n");
    let new_caret = (lo as isize + caret_delta).max(0) as usize;
    let clamped = new_caret.min(out.chars().count());
    (out, clamped)
}

/// Finds all case-insensitive occurrences of `query` in `text`, returning 0-based char `(start, end)` pairs.
#[must_use]
pub fn find_all_matches(text: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let hay: Vec<char> = text.chars().map(|c| c.to_ascii_lowercase()).collect();
    let needle: Vec<char> = query.chars().map(|c| c.to_ascii_lowercase()).collect();
    if needle.len() > hay.len() {
        return Vec::new();
    }

    let mut matches = Vec::new();
    let mut i = 0usize;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == needle[..] {
            matches.push((i, i + needle.len()));
            i += needle.len();
        } else {
            i += 1;
        }
    }
    matches
}

/// Replaces a single `(start_char, end_char)` match in `text` with `replacement`.
#[must_use]
pub fn replace_char_range(
    text: &str,
    start_char: usize,
    end_char: usize,
    replacement: &str,
) -> (String, usize) {
    let start_b = byte_index_from_char(text, start_char);
    let end_b = byte_index_from_char(text, end_char);
    let mut out = String::with_capacity(text.len() + replacement.len());
    out.push_str(&text[..start_b]);
    out.push_str(replacement);
    out.push_str(&text[end_b..]);
    (out, start_char + replacement.chars().count())
}

/// Replaces all case-insensitive occurrences of `query` in `text` with `replacement`.
/// Returns `(new_text, replaced_count)`.
#[must_use]
pub fn replace_all_matches(text: &str, query: &str, replacement: &str) -> (String, usize) {
    let matches = find_all_matches(text, query);
    if matches.is_empty() {
        return (text.to_owned(), 0);
    }
    let count = matches.len();
    let mut out = String::with_capacity(text.len());
    let mut prev_char = 0usize;
    for (s, e) in matches {
        let prev_b = byte_index_from_char(text, prev_char);
        let s_b = byte_index_from_char(text, s);
        out.push_str(&text[prev_b..s_b]);
        out.push_str(replacement);
        prev_char = e;
    }
    let tail_b = byte_index_from_char(text, prev_char);
    out.push_str(&text[tail_b..]);
    (out, count)
}

/// Applies an autocomplete item by replacing the `prefix_len` characters immediately
/// before `caret_char` with `insert_text`.
///
/// If `insert_text` ends with `()` or `("")`, places the caret neatly inside the parentheses/quotes.
#[must_use]
pub fn apply_completion(
    text: &str,
    caret_char: usize,
    prefix_len: usize,
    insert_text: &str,
) -> (String, usize) {
    let start_char = caret_char.saturating_sub(prefix_len);
    let (out, end_caret) = replace_char_range(text, start_char, caret_char, insert_text);
    let adjusted_caret = if insert_text.ends_with("(\"\")") {
        end_caret.saturating_sub(2)
    } else if insert_text.ends_with("()") && insert_text != "time()" && insert_text != "bounce_3d()"
    {
        end_caret.saturating_sub(1)
    } else {
        end_caret
    };
    (out, adjusted_caret)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_between_char_index_and_line_col_accurately() {
        let src = "fn on_start() {\n    log(\"hi\")\n}";
        assert_eq!(char_index_to_line_col(src, 0), (1, 1));
        assert_eq!(char_index_to_line_col(src, 16), (2, 1));
        assert_eq!(char_index_to_line_col(src, 20), (2, 5));
        assert_eq!(line_col_to_char_index(src, 2, 5), 20);
        assert_eq!(line_col_to_char_index(src, 3, 1), 30);
    }

    #[test]
    fn auto_indents_and_expands_brace_blocks_on_enter() {
        let src = "fn on_start() {}";
        let (expanded, caret) = apply_enter_auto_indent(src, 15);
        assert_eq!(expanded, "fn on_start() {\n    \n}");
        assert_eq!(caret, 20);

        let src2 = "    let a = 1";
        let (indented, caret2) = apply_enter_auto_indent(src2, src2.len());
        assert_eq!(indented, "    let a = 1\n    ");
        assert_eq!(caret2, indented.len());
    }

    #[test]
    fn auto_closes_and_skips_matching_brackets_and_quotes() {
        let prev = "log";
        let curr = "log(";
        let (closed, caret) = maybe_apply_auto_close(prev, curr, 4).expect("auto close");
        assert_eq!(closed, "log()");
        assert_eq!(caret, 4);

        // Typing `)` when `)` is already next skips it instead of duplicating
        let (skipped, caret2) = maybe_apply_auto_close("log()", "log())", 5).expect("skip closer");
        assert_eq!(skipped, "log()");
        assert_eq!(caret2, 5);
    }

    #[test]
    fn toggles_single_and_multi_line_comments() {
        let src = "    let x = 1\n    let y = 2";
        let (commented, _) = toggle_line_comments(src, 5, 22);
        assert_eq!(commented, "    // let x = 1\n    // let y = 2");

        let (uncommented, _) = toggle_line_comments(&commented, 5, 28);
        assert_eq!(uncommented, src);
    }

    #[test]
    fn finds_and_replaces_case_insensitive_matches() {
        let src = "let speed = 1.0\nmove_by(SPEED, 0.0, 0.0)";
        let matches = find_all_matches(src, "speed");
        assert_eq!(matches.len(), 2);

        let (replaced, count) = replace_all_matches(src, "speed", "vel");
        assert_eq!(count, 2);
        assert_eq!(replaced, "let vel = 1.0\nmove_by(vel, 0.0, 0.0)");
    }
}
