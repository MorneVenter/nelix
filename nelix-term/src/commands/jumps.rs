//! Saving selections in the jumplist and returning to them.

use super::*;

// Store a jump on the jumplist.
pub(super) fn push_jump(view: &mut View, doc: &mut Document) {
    view.push_jump(doc);
}

pub(super) fn jump_forward(cx: &mut Context) {
    cx.editor.jump_forward(cx.editor.tree.focus, cx.count());
}

pub(super) fn jump_backward(cx: &mut Context) {
    cx.editor.jump_backward(cx.editor.tree.focus, cx.count());
}

pub(super) fn save_selection(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    push_jump(view, doc);
    cx.editor.set_status("Selection saved to jumplist");
}
