//! Native `egui` VS Code-style code surface:
//! - Comfortable VS Code line height (`22px`) & wide right-aligned line-number gutter
//! - Active line highlight bar + active line number highlight + vertical indent guides
//! - Exact-span wavy red squiggle underlines for real ForgeScript parser diagnostics
//! - Real parser-backed floating Autocomplete popup anchored below the caret
//! - Interactive VS Code-style right-side Minimap with syntax-colored miniature lines & viewport slider

use egui::epaint::Shape;
use egui::text::{CCursor, CCursorRange};
use egui::{Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use rustforge_script::{
    CompletionItem, DiagnosticSeverity, ScriptAnalysis, complete_at,
};

use super::editing::{
    apply_completion, apply_enter_auto_indent, char_index_to_line_col, find_all_matches,
    insert_spaces_tab, line_col_to_char_index, maybe_apply_auto_close, toggle_line_comments,
};
use super::highlight::{
    CODE_FONT_SIZE, CODE_LINE_HEIGHT, highlight_code, minimap_spans_for_line,
};
use super::state::ScriptEditorState;
use crate::ui::theme;

const GUTTER_WIDTH: f32 = 56.0;
const GUTTER_CODE_GAP: f32 = 16.0;
const MINIMAP_WIDTH: f32 = 92.0;

const BG_EDITOR: Color32 = theme::BG_BASE;
const BG_ACTIVE_LINE: Color32 = theme::BG_ACTIVE_LINE;
const BORDER_ACTIVE_LINE: Color32 = theme::BORDER_ACTIVE_LINE;
const GUTTER_BORDER: Color32 = theme::BORDER_SUBTLE;
const GUTTER_TEXT_DIM: Color32 = theme::TEXT_MUTED;
const GUTTER_TEXT_ACTIVE: Color32 = theme::TEXT_BRIGHT;
const INDENT_GUIDE: Color32 = theme::INDENT_GUIDE;
const ACCENT_BLUE: Color32 = theme::ACCENT_BLUE;
const ERROR_RED: Color32 = theme::ACCENT_RED;
const WARN_AMBER: Color32 = theme::ACCENT_AMBER;
const FIND_MATCH_BG: Color32 = theme::FIND_MATCH_BG;
const FIND_ACTIVE_BG: Color32 = theme::FIND_ACTIVE_BG;

/// Renders the main code editing canvas (gutter + active line highlight + indent guides +
/// TextEdit + red squiggles + autocomplete popup + right-side interactive Minimap).
pub fn draw_code_area(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    state: &mut ScriptEditorState,
    analysis: &ScriptAnalysis,
) {
    let Some(tab_idx) = (state.active_tab < state.tabs.len()).then_some(state.active_tab) else {
        return;
    };

    let editor_id = egui::Id::new(("rustforge_script_code_edit", tab_idx));
    let is_forgescript = state.tabs[tab_idx].is_forgescript();
    let extension = state.tabs[tab_idx].extension().to_owned();

    // Precompute real parser-backed autocomplete items for the current caret position
    let (ac_prefix, ac_items): (String, Vec<CompletionItem>) = if is_forgescript {
        let tab = &state.tabs[tab_idx];
        complete_at(&tab.buffer, analysis, tab.cursor_line, tab.cursor_col)
    } else {
        (String::new(), Vec::new())
    };
    if ac_items.is_empty() {
        state.autocomplete_open = false;
    } else if state.autocomplete_selected >= ac_items.len() {
        state.autocomplete_selected = 0;
    }

    // Check if the code editor currently has keyboard focus
    let has_code_focus = ctx.memory(|m| m.has_focus(editor_id));

    // Intercept special editor keys BEFORE TextEdit processes them
    let mut manual_edit_applied = false;
    if has_code_focus && !state.quick_open_visible {
        // 1. Autocomplete navigation & acceptance
        if state.autocomplete_open && !ac_items.is_empty() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
                state.autocomplete_selected = (state.autocomplete_selected + 1) % ac_items.len();
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
                state.autocomplete_selected = if state.autocomplete_selected == 0 {
                    ac_items.len() - 1
                } else {
                    state.autocomplete_selected - 1
                };
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                state.autocomplete_open = false;
                state.autocomplete_dismissed_at = Some(state.tabs[tab_idx].cursor_char);
            } else if ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
            }) {
                let item = &ac_items[state.autocomplete_selected];
                let tab = &mut state.tabs[tab_idx];
                tab.undo_stack.push(tab.buffer.clone(), tab.cursor_char);
                let (new_buf, new_caret) = apply_completion(
                    &tab.buffer,
                    tab.cursor_char,
                    ac_prefix.chars().count(),
                    &item.insert_text,
                );
                tab.buffer = new_buf;
                tab.dirty = true;
                tab.cursor_char = new_caret;
                tab.selection_end_char = new_caret;
                tab.pending_cursor_char = Some(new_caret);
                state.autocomplete_open = false;
                manual_edit_applied = true;
            }
        }

        // 2. Ctrl+Space: force-open real parser-backed autocomplete
        if is_forgescript
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Space))
        {
            state.autocomplete_dismissed_at = None;
            state.autocomplete_open = !ac_items.is_empty();
            state.autocomplete_selected = 0;
        }

        // 3. Ctrl+Z (Undo) / Ctrl+Y or Ctrl+Shift+Z (Redo)
        if !manual_edit_applied {
            let undo_pressed =
                ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Z));
            let redo_pressed = ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::CTRL, egui::Key::Y)
                    || i.consume_key(
                        egui::Modifiers::CTRL.plus(egui::Modifiers::SHIFT),
                        egui::Key::Z,
                    )
            });

            if undo_pressed {
                let tab = &mut state.tabs[tab_idx];
                if let Some(snap) = tab.undo_stack.undo(&tab.buffer, tab.cursor_char) {
                    tab.buffer = snap.text;
                    tab.cursor_char = snap.caret;
                    tab.selection_end_char = snap.caret;
                    tab.pending_cursor_char = Some(snap.caret);
                    tab.dirty = true;
                    manual_edit_applied = true;
                }
            } else if redo_pressed {
                let tab = &mut state.tabs[tab_idx];
                if let Some(snap) = tab.undo_stack.redo(&tab.buffer, tab.cursor_char) {
                    tab.buffer = snap.text;
                    tab.cursor_char = snap.caret;
                    tab.selection_end_char = snap.caret;
                    tab.pending_cursor_char = Some(snap.caret);
                    tab.dirty = true;
                    manual_edit_applied = true;
                }
            }
        }

        // 4. Ctrl+/ : Toggle line comments (`// `)
        if !manual_edit_applied
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Slash))
        {
            let tab = &mut state.tabs[tab_idx];
            tab.undo_stack.push(tab.buffer.clone(), tab.cursor_char);
            let (new_buf, new_caret) =
                toggle_line_comments(&tab.buffer, tab.cursor_char, tab.selection_end_char);
            tab.buffer = new_buf;
            tab.dirty = true;
            tab.cursor_char = new_caret;
            tab.selection_end_char = new_caret;
            tab.pending_cursor_char = Some(new_caret);
            manual_edit_applied = true;
        }

        // 5. Enter: VS Code auto-indent (and `{|}` block expansion)
        if !manual_edit_applied
            && !state.autocomplete_open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
        {
            let tab = &mut state.tabs[tab_idx];
            tab.undo_stack.push(tab.buffer.clone(), tab.cursor_char);
            let (new_buf, new_caret) = apply_enter_auto_indent(&tab.buffer, tab.cursor_char);
            tab.buffer = new_buf;
            tab.dirty = true;
            tab.cursor_char = new_caret;
            tab.selection_end_char = new_caret;
            tab.pending_cursor_char = Some(new_caret);
            manual_edit_applied = true;
        }

        // 6. Tab: insert 4 spaces instead of tabbing focus out of the editor
        if !manual_edit_applied
            && !state.autocomplete_open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
        {
            let tab = &mut state.tabs[tab_idx];
            tab.undo_stack.push(tab.buffer.clone(), tab.cursor_char);
            let (new_buf, new_caret) = insert_spaces_tab(&tab.buffer, tab.cursor_char);
            tab.buffer = new_buf;
            tab.dirty = true;
            tab.cursor_char = new_caret;
            tab.selection_end_char = new_caret;
            tab.pending_cursor_char = Some(new_caret);
            manual_edit_applied = true;
        }
    }

    // Reserve right-side Minimap panel inside the code surface (VS Code Foto 3!)
    let total_rect = ui.available_rect_before_wrap();
    let viewport_height = total_rect.height().max(120.0);
    let show_minimap = state.show_minimap && total_rect.width() > 360.0;

    if show_minimap {
        egui::SidePanel::right("script_code_minimap")
            .resizable(false)
            .exact_width(MINIMAP_WIDTH)
            .frame(
                egui::Frame::NONE
                    .fill(BG_EDITOR)
                    .stroke(Stroke::new(1.0_f32, GUTTER_BORDER))
                    .inner_margin(Margin::same(0)),
            )
            .show_inside(ui, |ui| {
                draw_minimap(ui, &mut state.tabs[tab_idx], analysis, viewport_height);
            });
    }

    // Main scrollable code + gutter panel
    let mut caret_screen_pos: Option<Pos2> = None;
    let find_matches = if state.find_open && !state.find_query.is_empty() {
        find_all_matches(&state.tabs[tab_idx].buffer, &state.find_query)
    } else {
        Vec::new()
    };
    let active_find_idx = if find_matches.is_empty() {
        0
    } else {
        state.find_match_index.min(find_matches.len() - 1)
    };

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(BG_EDITOR).inner_margin(Margin::same(0)))
        .show_inside(ui, |ui| {
            let mut scroll = egui::ScrollArea::both()
                .id_salt(("rustforge_script_scroll", tab_idx))
                .auto_shrink([false, false]);

            // Apply one-shot scroll requests (from Problems click, Find jump, or Minimap drag)
            if let Some(target_y) = state.tabs[tab_idx].pending_scroll_y.take() {
                scroll = scroll.vertical_scroll_offset(target_y.max(0.0));
            } else if let Some(target_line) = state.tabs[tab_idx].pending_scroll_line.take() {
                let target_y = ((target_line.saturating_sub(1)) as f32 * CODE_LINE_HEIGHT
                    - viewport_height * 0.35)
                    .max(0.0);
                scroll = scroll.vertical_scroll_offset(target_y);
            }

            let scroll_out = scroll.show(ui, |ui| {
                let tab = &mut state.tabs[tab_idx];
                let prev_buffer = tab.buffer.clone();
                let prev_caret = tab.cursor_char;

                let line_count = tab.buffer.split('\n').count().max(26);
                let content_min_height =
                    (line_count as f32 * CODE_LINE_HEIGHT + 40.0).max(viewport_height);

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    // 1. Reserve Gutter Column (drawn accurately once we have galley coordinates)
                    let (gutter_rect, _) = ui.allocate_exact_size(
                        Vec2::new(GUTTER_WIDTH, content_min_height),
                        Sense::hover(),
                    );

                    // 2. Reserve horizontal breathing gap between Gutter and Code text
                    let (gap_rect, _) = ui.allocate_exact_size(
                        Vec2::new(GUTTER_CODE_GAP, content_min_height),
                        Sense::hover(),
                    );

                    // 3. Pre-allocate ShapeIdx slots strictly BEHIND TextEdit for active line,
                    //    find highlights, and vertical indent guides!
                    let active_line_bg_slot = ui.painter().add(Shape::Noop);
                    let active_line_top_slot = ui.painter().add(Shape::Noop);
                    let active_line_bot_slot = ui.painter().add(Shape::Noop);
                    let indent_guides_slot = ui.painter().add(Shape::Noop);
                    let find_highlights_slot = ui.painter().add(Shape::Noop);

                    let code_width = (ui.available_width() - 8.0).max(420.0);
                    let ext_for_layout = extension.clone();
                    let mut layouter = |ui: &egui::Ui, text: &str, _wrap_width: f32| {
                        let mut job = highlight_code(text, &ext_for_layout);
                        job.wrap.max_width = f32::INFINITY;
                        ui.fonts(|f| f.layout_job(job))
                    };

                    let mut output = egui::TextEdit::multiline(&mut tab.buffer)
                        .id(editor_id)
                        .font(FontId::monospace(CODE_FONT_SIZE))
                        .code_editor()
                        .frame(false)
                        .lock_focus(true)
                        .margin(Vec2::new(0.0, 8.0))
                        .desired_rows(line_count.max(28))
                        .desired_width(code_width)
                        .layouter(&mut layouter)
                        .show(ui);

                    // Apply pending cursor jump (from Undo/Redo, Auto-indent, Autocomplete, Problems)
                    if let Some(target_char) = tab.pending_cursor_char.take() {
                        let clamped = target_char.min(tab.buffer.chars().count());
                        output
                            .state
                            .cursor
                            .set_char_range(Some(CCursorRange::one(CCursor::new(clamped))));
                        output.state.clone().store(ctx, editor_id);
                        output.response.request_focus();
                        tab.cursor_char = clamped;
                        tab.selection_end_char = clamped;
                    } else if let Some(range) = output.cursor_range {
                        tab.cursor_char = range.primary.ccursor.index;
                        tab.selection_end_char = range.secondary.ccursor.index;
                    }

                    // Handle user edits typed directly into TextEdit
                    if output.response.changed() && !manual_edit_applied {
                        tab.undo_stack.push(prev_buffer.clone(), prev_caret);
                        tab.dirty = true;

                        // Auto-close pairs (`()`, `{}`, `[]`, `""`) or skip matching closer
                        if let Some((auto_buf, auto_caret)) =
                            maybe_apply_auto_close(&prev_buffer, &tab.buffer, tab.cursor_char)
                        {
                            tab.buffer = auto_buf;
                            tab.cursor_char = auto_caret;
                            tab.selection_end_char = auto_caret;
                            output.state.cursor.set_char_range(Some(CCursorRange::one(
                                CCursor::new(auto_caret),
                            )));
                            output.state.store(ctx, editor_id);
                        }

                        // Auto-trigger parser-backed autocomplete when typing `self.` or 2+ chars
                        if is_forgescript {
                            let (ln, col) = char_index_to_line_col(&tab.buffer, tab.cursor_char);
                            let line_str = tab.buffer.split('\n').nth(ln.saturating_sub(1)).unwrap_or("");
                            let before: String =
                                line_str.chars().take(col.saturating_sub(1)).collect();
                            let trailing_ident_len = before
                                .chars()
                                .rev()
                                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                                .count();
                            let triggered = before.ends_with("self.") || trailing_ident_len >= 2;
                            if triggered
                                && state.autocomplete_dismissed_at != Some(tab.cursor_char)
                            {
                                state.autocomplete_open = true;
                                state.autocomplete_selected = 0;
                                state.autocomplete_dismissed_at = None;
                            } else if !triggered {
                                state.autocomplete_open = false;
                            }
                        }
                    }

                    // Update live 1-based (line, col)
                    let (cur_line, cur_col) = char_index_to_line_col(&tab.buffer, tab.cursor_char);
                    tab.cursor_line = cur_line;
                    tab.cursor_col = cur_col;

                    let galley = &output.galley;
                    let galley_pos = output.galley_pos;
                    let char_width = ui.fonts(|f| {
                        f.glyph_width(&FontId::monospace(CODE_FONT_SIZE), '0')
                    });

                    // Compute exact active-line screen rectangle using galley
                    let active_line_start_char = line_col_to_char_index(&tab.buffer, cur_line, 1);
                    let active_rect_local = pos_at_char(galley, active_line_start_char);
                    let active_y_min = galley_pos.y + active_rect_local.min.y;
                    let active_row_h = active_rect_local.height().max(CODE_LINE_HEIGHT);
                    let active_band = Rect::from_min_max(
                        Pos2::new(gap_rect.min.x, active_y_min),
                        Pos2::new(output.response.rect.right().max(gap_rect.max.x + code_width), active_y_min + active_row_h),
                    );

                    // Paint active line highlight band STRICTLY BEHIND text!
                    ui.painter().set(
                        active_line_bg_slot,
                        Shape::rect_filled(active_band, 0.0, BG_ACTIVE_LINE),
                    );
                    ui.painter().set(
                        active_line_top_slot,
                        Shape::line_segment(
                            [active_band.left_top(), active_band.right_top()],
                            Stroke::new(1.0_f32, BORDER_ACTIVE_LINE),
                        ),
                    );
                    ui.painter().set(
                        active_line_bot_slot,
                        Shape::line_segment(
                            [active_band.left_bottom(), active_band.right_bottom()],
                            Stroke::new(1.0_f32, BORDER_ACTIVE_LINE),
                        ),
                    );

                    // Paint vertical indent guides (every 4 spaces) strictly behind text
                    let mut guide_shapes = Vec::new();
                    let mut line_char_offset = 0usize;
                    for line_str in tab.buffer.split('\n') {
                        let leading_spaces = line_str.chars().take_while(|&c| c == ' ').count();
                        let levels = leading_spaces / 4;
                        if levels > 0 {
                            let row_local = pos_at_char(galley, line_char_offset);
                            let y0 = galley_pos.y + row_local.min.y;
                            let y1 = y0 + row_local.height().max(CODE_LINE_HEIGHT);
                            for lvl in 1..=levels {
                                let x = galley_pos.x + (lvl * 4) as f32 * char_width + 0.5;
                                guide_shapes.push(Shape::line_segment(
                                    [Pos2::new(x, y0), Pos2::new(x, y1)],
                                    Stroke::new(1.0_f32, INDENT_GUIDE),
                                ));
                            }
                        }
                        line_char_offset += line_str.chars().count() + 1;
                    }
                    ui.painter().set(indent_guides_slot, Shape::Vec(guide_shapes));

                    // Paint Find match highlight boxes strictly behind text
                    if !find_matches.is_empty() {
                        let mut match_shapes = Vec::new();
                        for (idx, &(s_char, e_char)) in find_matches.iter().enumerate() {
                            let r0 = pos_at_char(galley, s_char);
                            let r1 = pos_at_char(galley, e_char);
                            if (r0.min.y - r1.min.y).abs() < 4.0 {
                                let rect = Rect::from_min_max(
                                    Pos2::new(galley_pos.x + r0.min.x, galley_pos.y + r0.min.y + 1.0),
                                    Pos2::new(galley_pos.x + r1.min.x, galley_pos.y + r0.max.y - 1.0),
                                );
                                let fill = if idx == active_find_idx {
                                    FIND_ACTIVE_BG
                                } else {
                                    FIND_MATCH_BG
                                };
                                match_shapes.push(Shape::rect_filled(rect, 2.0, fill));
                            }
                        }
                        ui.painter()
                            .set(find_highlights_slot, Shape::Vec(match_shapes));
                    }

                    // Paint Gutter background, right hairline border, active line left accent bar,
                    // and crisply spaced right-aligned line numbers aligned to `galley`!
                    let painter = ui.painter();
                    painter.rect_filled(gutter_rect, 0.0, BG_EDITOR);
                    painter.line_segment(
                        [gutter_rect.right_top(), gutter_rect.right_bottom()],
                        Stroke::new(1.0_f32, GUTTER_BORDER),
                    );

                    // Active line highlight inside gutter + crisp left 2px accent indicator
                    let gutter_active_band = Rect::from_min_max(
                        Pos2::new(gutter_rect.min.x, active_y_min),
                        Pos2::new(gutter_rect.max.x, active_y_min + active_row_h),
                    );
                    painter.rect_filled(gutter_active_band, 0.0, BG_ACTIVE_LINE);
                    painter.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(gutter_rect.min.x, active_y_min),
                            Pos2::new(gutter_rect.min.x + 2.5, active_y_min + active_row_h),
                        ),
                        0.0,
                        ACCENT_BLUE,
                    );

                    let gutter_font = FontId::monospace(CODE_FONT_SIZE - 0.5);
                    let actual_lines: Vec<&str> = tab.buffer.split('\n').collect();
                    let mut char_cursor = 0usize;
                    let mut last_y = galley_pos.y;
                    for ln in 1..=line_count {
                        let (y_center, row_h) = if ln <= actual_lines.len() {
                            let local = pos_at_char(galley, char_cursor);
                            let h = local.height().max(CODE_LINE_HEIGHT);
                            let y = galley_pos.y + local.min.y;
                            last_y = y + h;
                            char_cursor += actual_lines[ln - 1].chars().count() + 1;
                            (y + h * 0.5, h)
                        } else {
                            let y = last_y;
                            last_y += CODE_LINE_HEIGHT;
                            (y + CODE_LINE_HEIGHT * 0.5, CODE_LINE_HEIGHT)
                        };

                        // Draw subtle red dot in gutter if this line has a parser diagnostic
                        let line_has_err = analysis
                            .diagnostics
                            .iter()
                            .any(|d| d.line == ln && d.severity == DiagnosticSeverity::Error);
                        if line_has_err {
                            painter.circle_filled(
                                Pos2::new(gutter_rect.min.x + 9.0, y_center),
                                3.0,
                                ERROR_RED,
                            );
                        }

                        let num_color = if ln == cur_line {
                            GUTTER_TEXT_ACTIVE
                        } else {
                            GUTTER_TEXT_DIM
                        };
                        let _ = row_h;
                        painter.text(
                            Pos2::new(gutter_rect.max.x - 10.0, y_center),
                            egui::Align2::RIGHT_CENTER,
                            ln.to_string(),
                            gutter_font.clone(),
                            num_color,
                        );
                    }

                    // Paint exact-span wavy RED SQUIGGLE underlines for every real parser diagnostic!
                    let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
                    for diag in &analysis.diagnostics {
                        let start_c = line_col_to_char_index(&tab.buffer, diag.line, diag.col);
                        let end_c = (start_c + diag.length.max(1)).min(tab.buffer.chars().count());
                        let r0 = pos_at_char(galley, start_c);
                        let r1 = pos_at_char(galley, end_c);
                        let x_start = galley_pos.x + r0.min.x;
                        let x_end = (galley_pos.x + r1.min.x).max(x_start + char_width.max(8.0));
                        let y_base = galley_pos.y + r0.max.y - 3.0;
                        let color = match diag.severity {
                            DiagnosticSeverity::Error => ERROR_RED,
                            DiagnosticSeverity::Warning => WARN_AMBER,
                        };
                        draw_squiggle(painter, x_start, x_end, y_base, color);

                        // Hover tooltip explaining the exact parser diagnostic
                        let hit_rect = Rect::from_min_max(
                            Pos2::new(x_start - 2.0, galley_pos.y + r0.min.y),
                            Pos2::new(x_end + 2.0, galley_pos.y + r0.max.y),
                        );
                        if pointer_pos.is_some_and(|p| hit_rect.contains(p)) {
                            egui::show_tooltip_at_pointer(
                                ctx,
                                ui.layer_id(),
                                egui::Id::new(("diag_tooltip", diag.line, diag.col)),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "Ln {}, Col {}: {}",
                                            diag.line, diag.col, diag.message
                                        ))
                                        .color(color)
                                        .small(),
                                    );
                                },
                            );
                        }
                    }

                    // Capture exact screen position directly under the caret for Autocomplete popup
                    let caret_local = pos_at_char(galley, tab.cursor_char);
                    caret_screen_pos = Some(Pos2::new(
                        galley_pos.x + caret_local.min.x,
                        galley_pos.y + caret_local.max.y + 2.0,
                    ));
                });
            });

            state.tabs[tab_idx].scroll_offset_y = scroll_out.state.offset.y;
        });

    // Floating Parser-Backed Autocomplete Popup anchored directly below the caret
    if state.autocomplete_open && !ac_items.is_empty() && !state.quick_open_visible {
        if let Some(anchor) = caret_screen_pos {
            let screen = ctx.screen_rect();
            let popup_w = 340.0_f32;
            let popup_x = anchor.x.min(screen.right() - popup_w - 12.0).max(8.0);
            let popup_y = if anchor.y + 190.0 > screen.bottom() {
                (anchor.y - 190.0 - CODE_LINE_HEIGHT).max(8.0)
            } else {
                anchor.y
            };

            let mut clicked_idx: Option<usize> = None;
            egui::Area::new(egui::Id::new("rustforge_script_autocomplete"))
                .fixed_pos(Pos2::new(popup_x, popup_y))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(theme::BG_PANEL)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(theme::RADIUS_MD))
                        .inner_margin(Margin::same(4))
                        .show(ui, |ui| {
                            ui.set_width(popup_w);
                            egui::ScrollArea::vertical()
                                .id_salt("autocomplete_scroll")
                                .max_height(180.0)
                                .show(ui, |ui| {
                                    for (idx, item) in ac_items.iter().take(12).enumerate() {
                                        let selected = idx == state.autocomplete_selected;
                                        let row_fill = if selected {
                                            ACCENT_BLUE
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let resp = egui::Frame::NONE
                                            .fill(row_fill)
                                            .corner_radius(CornerRadius::same(theme::RADIUS_SM))
                                            .inner_margin(Margin::symmetric(6, 3))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{:>4}",
                                                            item.kind.badge()
                                                        ))
                                                        .monospace()
                                                        .size(theme::FONT_SMALL)
                                                        .color(if selected {
                                                            theme::TEXT_ON_ACCENT
                                                        } else {
                                                            theme::ACCENT_BLUE_SOFT
                                                        }),
                                                    );
                                                    ui.label(
                                                        RichText::new(&item.label)
                                                            .monospace()
                                                            .strong()
                                                            .color(if selected {
                                                                theme::TEXT_ON_ACCENT
                                                            } else {
                                                                theme::TEXT_BRIGHT
                                                            }),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(&item.detail)
                                                                        .small()
                                                                        .color(if selected {
                                                                            theme::TEXT_BRIGHT
                                                                        } else {
                                                                            theme::TEXT_MUTED
                                                                        }),
                                                                )
                                                                .truncate(),
                                                            );
                                                        },
                                                    );
                                                });
                                            })
                                            .response
                                            .interact(Sense::click());
                                        if resp.clicked() {
                                            clicked_idx = Some(idx);
                                        }
                                    }
                                });
                        });
                });

            if let Some(idx) = clicked_idx {
                let item = &ac_items[idx];
                let tab = &mut state.tabs[tab_idx];
                tab.undo_stack.push(tab.buffer.clone(), tab.cursor_char);
                let (new_buf, new_caret) = apply_completion(
                    &tab.buffer,
                    tab.cursor_char,
                    ac_prefix.chars().count(),
                    &item.insert_text,
                );
                tab.buffer = new_buf;
                tab.dirty = true;
                tab.cursor_char = new_caret;
                tab.selection_end_char = new_caret;
                tab.pending_cursor_char = Some(new_caret);
                state.autocomplete_open = false;
            }
        }
    }
}

/// Paints a crisp VS Code-style interactive Minimap on the right edge of the code editor.
fn draw_minimap(
    ui: &mut egui::Ui,
    tab: &mut super::state::OpenScriptTab,
    analysis: &ScriptAnalysis,
    viewport_height: f32,
) {
    let available = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(available, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, BG_EDITOR);

    let lines: Vec<&str> = tab.buffer.split('\n').collect();
    let total_lines = lines.len().max(1);
    let ext = tab.extension();

    // Scale minimap line pitch smoothly if a file is very long so it fits the minimap height
    let natural_pitch = 3.2_f32;
    let max_h = (rect.height() - 12.0).max(40.0);
    let line_pitch = (max_h / total_lines as f32).min(natural_pitch).max(1.2);
    let bar_h = (line_pitch * 0.68).clamp(1.0, 2.2);
    let char_px = 1.15_f32;
    let left_pad = rect.min.x + 8.0;
    let top_pad = rect.min.y + 6.0;
    let right_limit = rect.max.x - 6.0;

    // 1. Render miniature syntax-colored horizontal token strokes for every line
    for (idx, line) in lines.iter().enumerate() {
        let y = top_pad + idx as f32 * line_pitch;
        if y > rect.max.y {
            break;
        }
        let spans = minimap_spans_for_line(line, ext);
        for span in spans {
            let x0 = left_pad + span.start_col as f32 * char_px;
            let x1 = (left_pad + span.end_col as f32 * char_px).min(right_limit);
            if x0 < right_limit && x1 > x0 {
                let c = theme::with_alpha(span.color, 175);
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + bar_h)),
                    0.0,
                    c,
                );
            }
        }
    }

    // 2. Render active cursor line band inside Minimap
    let active_y = top_pad + tab.cursor_line.saturating_sub(1) as f32 * line_pitch;
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(rect.min.x, active_y - 0.5),
            Pos2::new(rect.max.x, active_y + bar_h + 0.5),
        ),
        0.0,
        theme::ACCENT_BLUE_TINT,
    );

    // 3. Render diagnostic markers on the right edge of the Minimap
    for diag in &analysis.diagnostics {
        let dy = top_pad + diag.line.saturating_sub(1) as f32 * line_pitch;
        let col = match diag.severity {
            DiagnosticSeverity::Error => ERROR_RED,
            DiagnosticSeverity::Warning => WARN_AMBER,
        };
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(rect.max.x - 5.0, dy),
                Pos2::new(rect.max.x - 1.0, dy + bar_h.max(2.5)),
            ),
            0.0,
            col,
        );
    }

    // 4. Render translucent VS Code viewport slider box
    let total_content_h = (total_lines as f32 * CODE_LINE_HEIGHT).max(viewport_height);
    let visible_lines = (viewport_height / CODE_LINE_HEIGHT).max(1.0);
    let top_visible_line = (tab.scroll_offset_y / CODE_LINE_HEIGHT).max(0.0);
    let slider_top = (top_pad + top_visible_line * line_pitch).clamp(rect.min.y, rect.max.y - 16.0);
    let slider_h = (visible_lines * line_pitch).clamp(18.0, rect.height());
    let slider_rect = Rect::from_min_max(
        Pos2::new(rect.min.x + 1.0, slider_top),
        Pos2::new(rect.max.x - 1.0, (slider_top + slider_h).min(rect.max.y)),
    );
    let slider_fill = if response.dragged() {
        theme::MINIMAP_SLIDER_DRAG
    } else if response.hovered() {
        theme::MINIMAP_SLIDER_HOVER
    } else {
        theme::MINIMAP_SLIDER_IDLE
    };
    painter.rect_filled(slider_rect, 0.0, slider_fill);

    // 5. Click or drag on Minimap scrolls the code editor directly!
    if (response.clicked() || response.dragged()) && total_content_h > 0.0 {
        if let Some(pos) = response.interact_pointer_pos() {
            let rel_y = (pos.y - top_pad).max(0.0);
            let clicked_line = (rel_y / line_pitch).clamp(0.0, total_lines as f32);
            let target_scroll_y =
                (clicked_line * CODE_LINE_HEIGHT - viewport_height * 0.4).max(0.0);
            let max_scroll = (total_content_h - viewport_height).max(0.0);
            tab.pending_scroll_y = Some(target_scroll_y.min(max_scroll));
        }
    }
}

/// Maps a 0-based character offset to its exact galley-local cursor rectangle.
fn pos_at_char(galley: &egui::Galley, char_idx: usize) -> Rect {
    let cursor = galley.from_ccursor(CCursor::new(char_idx));
    galley.pos_from_cursor(&cursor)
}

/// Draws a crisp zigzag wavy underline from `x_start` to `x_end` at baseline `y`.
fn draw_squiggle(painter: &egui::Painter, x_start: f32, x_end: f32, y: f32, color: Color32) {
    let step = 3.0_f32;
    let amp = 1.6_f32;
    let mut points = Vec::new();
    let mut x = x_start;
    let mut up = false;
    while x <= x_end {
        let dy = if up { -amp } else { amp };
        points.push(Pos2::new(x, y + dy));
        x += step;
        up = !up;
    }
    if points.len() < 2 {
        points.push(Pos2::new(x_end.max(x_start + 6.0), y));
    }
    painter.add(Shape::line(points, Stroke::new(1.25_f32, color)));
}
