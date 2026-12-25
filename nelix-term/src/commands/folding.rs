//! Closing and opening folds.

use nelix_core::folding::innermost_fold;
use nelix_view::{Editor, ViewId};

use super::Context;

/// Opens the closed fold at each cursor, or closes the smallest fold that the cursor is in.
pub(super) fn toggle_fold(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let mut lines: Vec<usize> = doc
        .selection(view.id)
        .iter()
        .map(|range| range.cursor_line(text))
        .collect();
    lines.sort_unstable();
    lines.dedup();
    let (closed, others): (Vec<_>, Vec<_>) = lines
        .into_iter()
        .partition(|&line| doc.closed_folds(view.id).is_header(text, line));

    let folds = if others.is_empty() {
        Vec::new()
    } else {
        doc.find_folds()
    };
    let mut to_close: Vec<_> = others
        .into_iter()
        .filter_map(|line| innermost_fold(&folds, line))
        .collect();
    to_close.dedup();
    if closed.is_empty() && to_close.is_empty() {
        cx.editor.set_error("Nothing to fold here");
        return;
    }

    for line in closed {
        doc.open_fold(view.id, line);
    }
    doc.close_folds(view.id, to_close);
}

pub(super) fn fold_all(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    let folds = doc.find_folds();
    if folds.is_empty() {
        cx.editor.set_error("Nothing to fold in this file");
        return;
    }
    doc.close_folds(view.id, folds);
}

pub(super) fn open_all_folds(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    doc.open_all_folds(view.id);
}

/// Opens or closes the fold with the header `line`. Returns whether there is one.
pub(crate) fn toggle_fold_at_header(editor: &mut Editor, view_id: ViewId, line: usize) -> bool {
    let doc = doc_mut!(editor, &view!(editor, view_id).doc);
    if doc.open_fold(view_id, line) {
        return true;
    }
    let folds = doc.find_folds();
    let Ok(index) = folds.binary_search_by_key(&line, |fold| fold.header) else {
        return false;
    };
    doc.close_folds(view_id, [folds[index]]);
    true
}
