//! Scrolling, and moving between and arranging splits.

use super::*;

pub fn scroll(cx: &mut Context, offset: usize, direction: Direction, sync_cursor: bool) {
    use Direction::*;
    let config = cx.editor.config();
    let (view, doc) = current!(cx.editor);
    let mut view_offset = doc.view_offset(view.id);

    let range = doc.selection(view.id).primary();
    let text = doc.text().slice(..);

    let cursor = range.cursor(text);
    let height = view.inner_height();

    let scrolloff = config.scrolloff.min(height.saturating_sub(1) / 2);
    let offset = match direction {
        Forward => offset as isize,
        Backward => -(offset as isize),
    };

    let doc_text = doc.text().slice(..);
    let viewport = view.inner_area(doc);
    let text_fmt = doc.text_format(viewport.width, None);
    // If the cursor moves along, the view and the cursor have to count the same rows.
    let annotations = if sync_cursor {
        view.text_annotations_without_cursor(doc)
    } else {
        view.text_annotations(doc, None)
    };
    let rows_above = annotations.rows_above_anchor(view_offset.anchor) as isize;
    (view_offset.anchor, view_offset.vertical_offset) = char_idx_at_visual_offset(
        doc_text,
        view_offset.anchor,
        view_offset.vertical_offset as isize - rows_above + offset,
        0,
        &text_fmt,
        &annotations,
    );

    if sync_cursor {
        let movement = match cx.editor.mode {
            Mode::Select => Movement::Extend,
            _ => Movement::Move,
        };
        let selection = doc.selection(view.id).clone().transform(|range| {
            move_by_rows(
                doc_text,
                range,
                direction,
                offset.unsigned_abs(),
                movement,
                &text_fmt,
                &annotations,
            )
        });
        drop(annotations);
        doc.set_view_offset(view.id, view_offset);
        doc.set_selection(view.id, selection);
        return;
    }

    drop(annotations);
    doc.set_view_offset(view.id, view_offset);
    let doc_text = doc.text().slice(..);
    let annotations = view.text_annotations(&*doc, None);
    let rows_above = annotations.rows_above_anchor(view_offset.anchor) as isize;

    let mut head;
    match direction {
        Forward => {
            let off;
            (head, off) = char_idx_at_visual_offset(
                doc_text,
                view_offset.anchor,
                (view_offset.vertical_offset + scrolloff) as isize - rows_above,
                0,
                &text_fmt,
                &annotations,
            );
            // The rows above the first line belong to it.
            if off != 0 && head != 0 {
                head = doc
                    .closed_folds(view.id)
                    .visible_or_below(doc_text, next_grapheme_boundary(doc_text, head));
            }
            if head <= cursor {
                return;
            }
        }
        Backward => {
            head = char_idx_at_visual_offset(
                doc_text,
                view_offset.anchor,
                (view_offset.vertical_offset + height).saturating_sub(scrolloff + 1) as isize
                    - rows_above,
                0,
                &text_fmt,
                &annotations,
            )
            .0;
            if head >= cursor {
                return;
            }
        }
    }

    let anchor = if cx.editor.mode == Mode::Select {
        range.anchor
    } else {
        head
    };

    // replace primary selection with an empty selection at cursor pos
    let prim_sel = Range::new(anchor, head);
    let mut sel = doc.selection(view.id).clone();
    let idx = sel.primary_index();
    sel = sel.replace(idx, prim_sel);
    drop(annotations);
    doc.set_selection(view.id, sel);
}

pub(super) fn page_up(cx: &mut Context) {
    let view = view!(cx.editor);
    let offset = view.inner_height();
    scroll(cx, offset, Direction::Backward, false);
}

pub(super) fn page_down(cx: &mut Context) {
    let view = view!(cx.editor);
    let offset = view.inner_height();
    scroll(cx, offset, Direction::Forward, false);
}

pub(super) fn half_page_up(cx: &mut Context) {
    let view = view!(cx.editor);
    let offset = view.inner_height() / 2;
    scroll(cx, offset, Direction::Backward, false);
}

pub(super) fn half_page_down(cx: &mut Context) {
    let view = view!(cx.editor);
    let offset = view.inner_height() / 2;
    scroll(cx, offset, Direction::Forward, false);
}

pub(super) fn page_cursor_up(cx: &mut Context) {
    let view = view!(cx.editor);
    let offset = view.inner_height();
    scroll(cx, offset, Direction::Backward, true);
}

pub(super) fn page_cursor_down(cx: &mut Context) {
    let view = view!(cx.editor);
    let offset = view.inner_height();
    scroll(cx, offset, Direction::Forward, true);
}

pub(super) fn page_cursor_half_up(cx: &mut Context) {
    let view = view!(cx.editor);
    let offset = view.inner_height() / 2;
    scroll(cx, offset, Direction::Backward, true);
}

pub(super) fn page_cursor_half_down(cx: &mut Context) {
    let view = view!(cx.editor);
    let offset = view.inner_height() / 2;
    scroll(cx, offset, Direction::Forward, true);
}

pub(super) fn rotate_view(cx: &mut Context) {
    // The file tree takes its turn between the last view and the first.
    let last = cx.editor.tree.traverse().next_back();
    if last.is_some_and(|(id, _)| id == cx.editor.tree.focus) && file_tree::focus_file_tree(cx) {
        return;
    }
    cx.editor.focus_next()
}

pub(super) fn rotate_view_reverse(cx: &mut Context) {
    let first = cx.editor.tree.traverse().next();
    if first.is_some_and(|(id, _)| id == cx.editor.tree.focus) && file_tree::focus_file_tree(cx) {
        return;
    }
    cx.editor.focus_prev()
}

pub(super) fn jump_view_right(cx: &mut Context) {
    let view = cx.editor.tree.focus;
    cx.editor.focus_direction(tree::Direction::Right);
    if cx.editor.tree.focus == view {
        file_tree::focus_file_tree_on(cx, tree::Side::Right);
    }
}

pub(super) fn jump_view_left(cx: &mut Context) {
    let view = cx.editor.tree.focus;
    cx.editor.focus_direction(tree::Direction::Left);
    if cx.editor.tree.focus == view {
        file_tree::focus_file_tree_on(cx, tree::Side::Left);
    }
}

pub(super) fn jump_view_up(cx: &mut Context) {
    cx.editor.focus_direction(tree::Direction::Up)
}

pub(super) fn jump_view_down(cx: &mut Context) {
    cx.editor.focus_direction(tree::Direction::Down)
}

pub(super) fn swap_view_right(cx: &mut Context) {
    cx.editor.swap_split_in_direction(tree::Direction::Right)
}

pub(super) fn swap_view_left(cx: &mut Context) {
    cx.editor.swap_split_in_direction(tree::Direction::Left)
}

pub(super) fn swap_view_up(cx: &mut Context) {
    cx.editor.swap_split_in_direction(tree::Direction::Up)
}

pub(super) fn swap_view_down(cx: &mut Context) {
    cx.editor.swap_split_in_direction(tree::Direction::Down)
}

pub(super) fn transpose_view(cx: &mut Context) {
    cx.editor.transpose_view()
}

/// How many cells a key without a count changes the size of a split by. A cell is higher than wide.
const WIDTH_STEP: usize = 4;
const HEIGHT_STEP: usize = 2;

fn resize_split(cx: &mut Context, layout: tree::Layout, step: usize, sign: i32) {
    let cells = cx.count.map_or(step, NonZeroUsize::get).min(1000) as i32;
    cx.editor.resize_split(layout, sign * cells);
}

pub(super) fn widen_view(cx: &mut Context) {
    resize_split(cx, tree::Layout::Vertical, WIDTH_STEP, 1);
}

pub(super) fn narrow_view(cx: &mut Context) {
    resize_split(cx, tree::Layout::Vertical, WIDTH_STEP, -1);
}

pub(super) fn heighten_view(cx: &mut Context) {
    resize_split(cx, tree::Layout::Horizontal, HEIGHT_STEP, 1);
}

pub(super) fn lower_view(cx: &mut Context) {
    resize_split(cx, tree::Layout::Horizontal, HEIGHT_STEP, -1);
}

pub(super) fn equalize_views(cx: &mut Context) {
    cx.editor.equalize_splits();
}

/// Open a new split in the given direction specified by the action.
///
/// Maintain the current view (both the cursor's position and view in document).
pub(super) fn split(editor: &mut Editor, action: Action) {
    let (view, doc) = current!(editor);
    let id = doc.id();
    let selection = doc.selection(view.id).clone();
    let offset = doc.view_offset(view.id);
    let folds = doc.folds_snapshot(view.id);

    editor.switch(id, action);

    // match the folds and the selection in the previous view
    let (view, doc) = current!(editor);
    doc.restore_folds(view.id, &folds);
    doc.set_selection(view.id, selection);
    // match the view scroll offset (switch doesn't handle this fully
    // since the selection is only matched after the split)
    doc.set_view_offset(view.id, offset);
}

pub(super) fn hsplit(cx: &mut Context) {
    split(cx.editor, Action::HorizontalSplit);
}

pub(super) fn hsplit_new(cx: &mut Context) {
    cx.editor.new_file(Action::HorizontalSplit);
}

pub(super) fn vsplit(cx: &mut Context) {
    split(cx.editor, Action::VerticalSplit);
}

pub(super) fn vsplit_new(cx: &mut Context) {
    cx.editor.new_file(Action::VerticalSplit);
}

pub(super) fn wclose(cx: &mut Context) {
    if cx.editor.tree.views().count() == 1
        && let Err(err) = typed::writing::buffers_remaining_impl(cx.editor)
    {
        cx.editor.set_error(err.to_string());
        return;
    }
    let view_id = view!(cx.editor).id;
    // close current split
    cx.editor.close(view_id);
}

pub(super) fn wonly(cx: &mut Context) {
    let views = cx
        .editor
        .tree
        .views()
        .map(|(v, focus)| (v.id, focus))
        .collect::<Vec<_>>();
    for (view_id, focus) in views {
        if !focus {
            cx.editor.close(view_id);
        }
    }
}

pub(super) fn align_view_top(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    align_view(doc, view, Align::Top);
}

pub(super) fn align_view_center(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    align_view(doc, view, Align::Center);
}

pub(super) fn align_view_bottom(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    align_view(doc, view, Align::Bottom);
}

pub(super) fn align_view_middle(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    let inner_width = view.inner_width(doc);
    let text_fmt = doc.text_format(inner_width, None);
    // there is no horizontal position when softwrap is enabled
    if text_fmt.soft_wrap {
        return;
    }
    let doc_text = doc.text().slice(..);
    let pos = doc.selection(view.id).primary().cursor(doc_text);
    let pos = visual_offset_from_block(
        doc_text,
        doc.view_offset(view.id).anchor,
        pos,
        &text_fmt,
        &view.text_annotations(doc, None),
    )
    .0;

    let mut offset = doc.view_offset(view.id);
    offset.horizontal_offset = pos
        .col
        .saturating_sub((view.inner_area(doc).width as usize) / 2);
    doc.set_view_offset(view.id, offset);
}

pub(super) fn scroll_up(cx: &mut Context) {
    scroll(cx, cx.count(), Direction::Backward, false);
}

pub(super) fn scroll_down(cx: &mut Context) {
    scroll(cx, cx.count(), Direction::Forward, false);
}
