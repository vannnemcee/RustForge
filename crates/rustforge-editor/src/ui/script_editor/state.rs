//! Persistent state for the fullscreen VS Code-style ForgeScript editor:
//! multi-file tabs, per-tab undo/redo stacks, Find/Replace, Quick Open (`Ctrl+P`),
//! Autocomplete, and bottom Problems/Output/Console state.

use std::collections::VecDeque;
use std::path::PathBuf;

const MAX_UNDO_SNAPSHOTS: usize = 128;

/// Snapshot of a single text buffer state + caret position for per-tab Undo/Redo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSnapshot {
    /// Full buffer contents.
    pub text: String,
    /// Caret character offset.
    pub caret: usize,
}

/// Bounded per-tab Undo/Redo history stack for the script code editor.
#[derive(Debug, Clone, Default)]
pub struct TextUndoStack {
    undo: VecDeque<TextSnapshot>,
    redo: Vec<TextSnapshot>,
}

impl TextUndoStack {
    /// Records `prev_text` before a mutation and clears the redo branch.
    pub fn push(&mut self, prev_text: String, prev_caret: usize) {
        if self.undo.back().is_some_and(|s| s.text == prev_text) {
            return;
        }
        if self.undo.len() >= MAX_UNDO_SNAPSHOTS {
            self.undo.pop_front();
        }
        self.undo.push_back(TextSnapshot {
            text: prev_text,
            caret: prev_caret,
        });
        self.redo.clear();
    }

    /// Undoes the latest change, pushing `current_text` onto the redo stack.
    pub fn undo(&mut self, current_text: &str, current_caret: usize) -> Option<TextSnapshot> {
        let prev = self.undo.pop_back()?;
        self.redo.push(TextSnapshot {
            text: current_text.to_owned(),
            caret: current_caret,
        });
        Some(prev)
    }

    /// Re-applies the latest undone change, pushing `current_text` back onto the undo stack.
    pub fn redo(&mut self, current_text: &str, current_caret: usize) -> Option<TextSnapshot> {
        let next = self.redo.pop()?;
        if self.undo.len() >= MAX_UNDO_SNAPSHOTS {
            self.undo.pop_front();
        }
        self.undo.push_back(TextSnapshot {
            text: current_text.to_owned(),
            caret: current_caret,
        });
        Some(next)
    }

    /// Returns `true` if there is at least one state to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Returns `true` if there is at least one state to redo.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

/// One open file tab inside the Script Editor workspace.
#[derive(Debug, Clone)]
pub struct OpenScriptTab {
    /// Project-relative path (e.g. `scripts/rotator_3d.rf`, `rustforge.ron`).
    pub rel_path: String,
    /// Current editable UTF-8 contents.
    pub buffer: String,
    /// `true` when unsaved edits exist.
    pub dirty: bool,
    /// Per-tab text undo/redo stack.
    pub undo_stack: TextUndoStack,
    /// Current caret character index.
    pub cursor_char: usize,
    /// Current selection anchor character index (equals `cursor_char` when no selection).
    pub selection_end_char: usize,
    /// 1-based cursor line number.
    pub cursor_line: usize,
    /// 1-based cursor column number.
    pub cursor_col: usize,
    /// Current vertical scroll offset in logical pixels (synced with Minimap).
    pub scroll_offset_y: f32,
    /// One-shot cursor placement requested by autocomplete, goto-line, or undo/redo.
    pub pending_cursor_char: Option<usize>,
    /// One-shot vertical scroll target (1-based line) requested by Problems/Find/Minimap.
    pub pending_scroll_line: Option<usize>,
    /// One-shot direct vertical pixel scroll offset requested by dragging the Minimap.
    pub pending_scroll_y: Option<f32>,
}

impl OpenScriptTab {
    /// Creates a clean open tab for `rel_path` with initial `buffer`.
    #[must_use]
    pub fn new(rel_path: impl Into<String>, buffer: impl Into<String>) -> Self {
        Self {
            rel_path: rel_path.into(),
            buffer: buffer.into(),
            dirty: false,
            undo_stack: TextUndoStack::default(),
            cursor_char: 0,
            selection_end_char: 0,
            cursor_line: 1,
            cursor_col: 1,
            scroll_offset_y: 0.0,
            pending_cursor_char: None,
            pending_scroll_line: None,
            pending_scroll_y: None,
        }
    }

    /// Short file name displayed on the tab pill.
    #[must_use]
    pub fn file_name(&self) -> &str {
        self.rel_path
            .rsplit('/')
            .next()
            .unwrap_or(self.rel_path.as_str())
    }

    /// Lowercase file extension without leading dot (`"rf"`, `"ron"`, `"wgsl"`, etc.).
    #[must_use]
    pub fn extension(&self) -> &str {
        self.rel_path
            .rsplit('.')
            .next()
            .filter(|_| self.rel_path.contains('.'))
            .unwrap_or("")
    }

    /// Returns `true` if this tab is a ForgeScript (`.rf`) file.
    #[must_use]
    pub fn is_forgescript(&self) -> bool {
        self.extension().eq_ignore_ascii_case("rf")
    }
}

/// Active icon selected on the left VS Code Activity Bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptActivityTab {
    /// Project file explorer (`scripts/`, `scenes/`, `rustforge.ron`, `+ New Script`).
    Explorer,
    /// In-file / project search sidebar.
    Search,
    /// Authoritative ForgeScript API reference.
    ApiDocs,
}

/// Active tab inside the Script Editor bottom panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptBottomTab {
    /// Live ForgeScript parser & static diagnostics.
    Problems,
    /// Script editor save/create/parse activity log.
    Output,
    /// Shared RustForge Engine runtime console.
    Console,
}

/// Full persistent state of the fullscreen VS Code-style Script Editor workspace.
#[derive(Debug, Clone)]
pub struct ScriptEditorState {
    /// Open file tabs in display order.
    pub tabs: Vec<OpenScriptTab>,
    /// Index of the currently focused tab inside `tabs`.
    pub active_tab: usize,
    /// Active view in the left Activity Bar.
    pub activity_tab: ScriptActivityTab,
    /// Whether the left sidebar (Explorer/Search/API Docs) is expanded.
    pub sidebar_open: bool,
    /// Whether the bottom Problems/Output/Console panel is expanded.
    pub bottom_panel_open: bool,
    /// Active tab in the bottom panel.
    pub bottom_tab: ScriptBottomTab,
    /// Whether the right-side VS Code Minimap is shown.
    pub show_minimap: bool,

    // Find & Replace (`Ctrl+F` / `Ctrl+H`)
    /// Whether the inline Find bar is open.
    pub find_open: bool,
    /// Whether the Replace row is also shown.
    pub replace_open: bool,
    /// Current search query string.
    pub find_query: String,
    /// Replacement text string.
    pub replace_text: String,
    /// Active match index (`0..matches.len()`).
    pub find_match_index: usize,
    /// One-shot focus request for the Find text input.
    pub find_focus_requested: bool,

    // Quick Open (`Ctrl+P`)
    /// Whether the floating Quick Open file picker palette is visible.
    pub quick_open_visible: bool,
    /// Filter query typed into Quick Open.
    pub quick_open_query: String,
    /// Currently highlighted row in Quick Open.
    pub quick_open_selected: usize,
    /// One-shot focus request for the Quick Open text input.
    pub quick_open_focus_requested: bool,

    // Real parser-backed Autocomplete
    /// Whether the autocomplete suggestion popup is open.
    pub autocomplete_open: bool,
    /// Currently highlighted suggestion index.
    pub autocomplete_selected: usize,
    /// Suppresses re-opening autocomplete after `Esc` until the caret moves.
    pub autocomplete_dismissed_at: Option<usize>,

    // Output log & Status Bar telemetry
    /// Script editor output messages (shown in the `Output` bottom tab).
    pub output_lines: Vec<String>,
    /// Live 1-based cursor line mirrored to the bottom status bar.
    pub status_line: usize,
    /// Live 1-based cursor column mirrored to the bottom status bar.
    pub status_col: usize,
    /// Live diagnostic error count for active tab.
    pub status_errors: usize,
    /// Live diagnostic warning count for active tab.
    pub status_warnings: usize,
    /// Live exported variable count for active ForgeScript tab.
    pub status_exports: usize,
    /// Live function count for active ForgeScript tab.
    pub status_functions: usize,
    /// `true` when the active tab is a `.rf` ForgeScript file.
    pub status_is_forgescript: bool,
    /// Project directory whose file list is currently cached (prevents per-frame disk I/O).
    pub cached_project_root: Option<PathBuf>,
    /// Cached project-relative text files (`scripts/*.rf`, `scenes/*.ron`, `rustforge.ron`).
    pub cached_project_files: Vec<String>,
}

impl Default for ScriptEditorState {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab: 0,
            activity_tab: ScriptActivityTab::Explorer,
            sidebar_open: true,
            bottom_panel_open: true,
            bottom_tab: ScriptBottomTab::Problems,
            show_minimap: true,
            find_open: false,
            replace_open: false,
            find_query: String::new(),
            replace_text: String::new(),
            find_match_index: 0,
            find_focus_requested: false,
            quick_open_visible: false,
            quick_open_query: String::new(),
            quick_open_selected: 0,
            quick_open_focus_requested: false,
            autocomplete_open: false,
            autocomplete_selected: 0,
            autocomplete_dismissed_at: None,
            output_lines: vec!["[ForgeScript] Script workspace initialized.".to_owned()],
            status_line: 1,
            status_col: 1,
            status_errors: 0,
            status_warnings: 0,
            status_exports: 0,
            status_functions: 0,
            status_is_forgescript: false,
            cached_project_root: None,
            cached_project_files: Vec::new(),
        }
    }
}

impl ScriptEditorState {
    /// Returns a shared reference to the active tab, if any.
    #[must_use]
    pub fn active_tab(&self) -> Option<&OpenScriptTab> {
        self.tabs.get(self.active_tab)
    }

    /// Returns a mutable reference to the active tab, if any.
    pub fn active_tab_mut(&mut self) -> Option<&mut OpenScriptTab> {
        self.tabs.get_mut(self.active_tab)
    }

    /// Opens `rel_path` in a new tab (or focuses it if already open).
    /// If the tab is already open and clean, updates its content from disk.
    pub fn open_or_focus_tab(&mut self, rel_path: &str, content: String) {
        let normalized = rel_path.replace('\\', "/");
        if let Some(idx) = self.tabs.iter().position(|t| t.rel_path == normalized) {
            self.active_tab = idx;
            if !self.tabs[idx].dirty {
                self.tabs[idx].buffer = content;
            }
        } else {
            self.tabs.push(OpenScriptTab::new(normalized, content));
            self.active_tab = self.tabs.len() - 1;
        }
    }

    /// Opens or focuses `rel_path` and positions the caret & scroll view at 1-based `(line, col)`.
    pub fn open_at_line(&mut self, rel_path: &str, content: String, line: usize, col: usize) {
        self.open_or_focus_tab(rel_path, content);
        if let Some(tab) = self.active_tab_mut() {
            let char_idx = super::editing::line_col_to_char_index(&tab.buffer, line, col);
            tab.cursor_char = char_idx;
            tab.selection_end_char = char_idx;
            tab.cursor_line = line.max(1);
            tab.cursor_col = col.max(1);
            tab.pending_cursor_char = Some(char_idx);
            tab.pending_scroll_line = Some(line.max(1));
        }
    }

    /// Jumps the active tab's cursor and viewport to 1-based `(line, col)`.
    pub fn jump_active_to(&mut self, line: usize, col: usize) {
        if let Some(tab) = self.active_tab_mut() {
            let char_idx = super::editing::line_col_to_char_index(&tab.buffer, line, col);
            tab.cursor_char = char_idx;
            tab.selection_end_char = char_idx;
            tab.cursor_line = line.max(1);
            tab.cursor_col = col.max(1);
            tab.pending_cursor_char = Some(char_idx);
            tab.pending_scroll_line = Some(line.max(1));
        }
    }

    /// Closes tab at `idx` and keeps `active_tab` in bounds.
    pub fn close_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.tabs.remove(idx);
            if self.tabs.is_empty() {
                self.active_tab = 0;
            } else if self.active_tab >= self.tabs.len() {
                self.active_tab = self.tabs.len() - 1;
            }
        }
    }

    /// Clears all open tabs (used when switching projects).
    pub fn clear_tabs(&mut self) {
        self.tabs.clear();
        self.active_tab = 0;
        self.autocomplete_open = false;
        self.find_open = false;
        self.quick_open_visible = false;
        self.invalidate_file_cache();
    }

    /// Invalidates the cached project text-file listing so the next frame rescans once.
    pub fn invalidate_file_cache(&mut self) {
        self.cached_project_root = None;
        self.cached_project_files.clear();
    }

    /// Marks the tab matching `rel_path` as saved (`dirty = false`) and logs to Output.
    pub fn mark_saved(&mut self, rel_path: &str) {
        let normalized = rel_path.replace('\\', "/");
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.rel_path == normalized) {
            tab.dirty = false;
        }
        self.push_output(format!("[Saved] {normalized}"));
    }

    /// Appends a line to the Script Editor Output panel (bounded to 200 entries).
    pub fn push_output(&mut self, line: impl Into<String>) {
        if self.output_lines.len() >= 200 {
            self.output_lines.remove(0);
        }
        self.output_lines.push(line.into());
    }
}
