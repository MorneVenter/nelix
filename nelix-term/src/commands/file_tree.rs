//! Moving between the splits and the file tree. The tree's own keys are in `ui/file_tree`.

use super::*;
use crate::ui::FileTreePanel;

fn with_tree(cx: &mut Context, change: impl FnOnce(&mut FileTreePanel, &mut Editor) + 'static) {
    cx.callback.push(Box::new(move |compositor, cx| {
        if let Some(view) = compositor.find::<ui::EditorView>() {
            change(&mut view.file_tree, cx.editor);
        }
    }));
}

pub(super) fn file_tree(cx: &mut Context) {
    with_tree(cx, |tree, editor| tree.toggle(editor));
}

/// Goes to the tree if it is beside the splits, and returns whether it is.
pub(super) fn focus_file_tree(cx: &mut Context) -> bool {
    let is_visible = cx.editor.tree.sidebar_area().is_some();
    if is_visible {
        with_tree(cx, |tree, editor| tree.focus(editor));
    }
    is_visible
}

/// Goes to the tree if it is on this side of the splits.
pub(super) fn focus_file_tree_on(cx: &mut Context, side: tree::Side) {
    if cx.editor.tree.sidebar_side() == side {
        focus_file_tree(cx);
    }
}
