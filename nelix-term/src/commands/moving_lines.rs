//! Moving the selected lines up or down.

use nelix_core::move_lines;

use super::*;

pub(super) fn move_lines_down(cx: &mut Context) {
    move_selected_lines(cx, Direction::Forward);
}

pub(super) fn move_lines_up(cx: &mut Context) {
    move_selected_lines(cx, Direction::Backward);
}

fn move_selected_lines(cx: &mut Context, direction: Direction) {
    let count = cx.count();
    let (view, doc) = current!(cx.editor);
    let folds = doc.closed_folds(view.id);
    let Some(moved) = move_lines::move_lines(
        doc.text(),
        doc.selection(view.id),
        direction,
        count,
        folds,
        doc.line_ending.as_str(),
    ) else {
        return;
    };
    // The folds that others move past would open.
    let mut folds = folds.ranges(doc.text().slice(..));
    for fold in &mut folds {
        let distance = fold.last_hidden - fold.header;
        fold.header = moved.new_line(fold.header);
        fold.last_hidden = fold.header + distance;
        fold.last = fold.last_hidden;
    }
    if doc.apply(&moved.transaction, view.id) && !folds.is_empty() {
        doc.open_all_folds(view.id);
        doc.close_folds(view.id, folds);
    }
}
